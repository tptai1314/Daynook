"use client";

import React, {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  FolderOpen,
  Heart,
  Music2,
  Pause,
  Play,
  Plus,
  Repeat,
  SkipBack,
  SkipForward,
  Square,
  Trash2,
  Volume2,
  WifiOff,
  X,
  Youtube,
} from "lucide-react";

import {
  AUDIO_CATEGORY_LABELS,
  formatAudioDuration,
  parseYouTubeUrl,
  type AudioCategory,
} from "@/domain/audio";
import {
  apiClient,
  type AudioTrack,
  type FavoriteAudio,
} from "@/repository/api-client";
import { useSyncEngine } from "@/service/sync-engine";

type PlayerTab = "local" | AudioCategory | "favorites" | "youtube";

interface LocalAudioTrack {
  id: string;
  title: string;
  objectUrl: string;
  sizeLabel: string;
}

interface ActivePlayback {
  kind: "local" | "builtin" | "youtube";
  id: string;
  title: string;
  subtitle: string;
  objectUrl?: string;
  youtubeEmbedUrl?: string;
}

export interface AudioPlaybackSummary {
  isPlaying: boolean;
  title: string | null;
}

export interface EmbeddedAudioPlayerProps {
  open: boolean;
  onClose: () => void;
  onSummaryChange?: (summary: AudioPlaybackSummary) => void;
}

function createAmbientSynth(volumePct: number) {
  if (typeof window === "undefined") return null;
  const AudioCtx =
    window.AudioContext ||
    (window as unknown as { webkitAudioContext?: typeof AudioContext })
      .webkitAudioContext;
  if (!AudioCtx) return null;

  try {
    const ctx = new AudioCtx();
    const masterGain = ctx.createGain();
    masterGain.gain.value = (volumePct / 100) * 0.08;
    masterGain.connect(ctx.destination);

    const freqs = [130.81, 196.0, 246.94, 329.63];
    const oscs = freqs.map((f) => {
      const osc = ctx.createOscillator();
      osc.type = "sine";
      osc.frequency.value = f;
      osc.connect(masterGain);
      osc.start();
      return osc;
    });

    return {
      setVolume: (pct: number) => {
        masterGain.gain.setTargetAtTime(
          (pct / 100) * 0.08,
          ctx.currentTime,
          0.08
        );
      },
      stop: () => {
        for (const osc of oscs) {
          try {
            osc.stop();
          } catch {
            // ignore
          }
        }
        void ctx.close().catch(() => {});
      },
    };
  } catch {
    return null;
  }
}

function formatFileSize(bytes: number): string {
  if (bytes < 1024 * 1024) {
    return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function stripExtension(filename: string): string {
  return filename.replace(/\.[^/.]+$/, "");
}

/**
 * Non-intrusive, slide-over Audio Player drawer controlled from the sidebar/header button.
 * Supports:
 * - Local audio files from the user's computer/phone (playlist + Next/Prev + Seek + Loop + Media Session)
 * - Built-in chill playlists (Không lời / Có lời / Mix) & Favorites
 * - Validated YouTube inline playback without leaving the tab
 * Keeps playing in the background when the drawer is closed, and can be completely stopped anytime.
 */
export function EmbeddedAudioPlayer({
  open,
  onClose,
  onSummaryChange,
}: EmbeddedAudioPlayerProps) {
  const { isOnline } = useSyncEngine();

  const [activeTab, setActiveTab] = useState<PlayerTab>("local");
  const [tracks, setTracks] = useState<AudioTrack[]>([]);
  const [favorites, setFavorites] = useState<FavoriteAudio[]>([]);
  const [localTracks, setLocalTracks] = useState<LocalAudioTrack[]>([]);

  const [active, setActive] = useState<ActivePlayback | null>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [volume, setVolume] = useState(65);
  const [loopOne, setLoopOne] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);

  // YouTube form state
  const [youtubeInput, setYoutubeInput] = useState("");
  const [youtubeTitle, setYoutubeTitle] = useState("");
  const [youtubeError, setYoutubeError] = useState<string | null>(null);
  const [isSavingFav, setIsSavingFav] = useState(false);

  const audioElRef = useRef<HTMLAudioElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const synthRef = useRef<ReturnType<typeof createAmbientSynth>>(null);
  const localTracksRef = useRef<LocalAudioTrack[]>([]);

  useEffect(() => {
    localTracksRef.current = localTracks;
  }, [localTracks]);

  const loadCatalog = useCallback(async () => {
    try {
      const res = await apiClient.audio.getCatalog();
      setTracks(res.tracks);
      setFavorites(res.favorites);
    } catch {
      // Offline or transient error
    }
  }, []);

  useEffect(() => {
    void loadCatalog();
  }, [loadCatalog]);

  const stopAmbientSynth = useCallback(() => {
    if (synthRef.current) {
      synthRef.current.stop();
      synthRef.current = null;
    }
  }, []);

  const stopLocalAudio = useCallback(() => {
    const el = audioElRef.current;
    if (el) {
      el.pause();
      el.currentTime = 0;
    }
    setCurrentTime(0);
    setDuration(0);
  }, []);

  // Cleanup audio & object URLs on unmount
  useEffect(() => {
    return () => {
      stopAmbientSynth();
      for (const item of localTracksRef.current) {
        URL.revokeObjectURL(item.objectUrl);
      }
    };
  }, [stopAmbientSynth]);

  // Notify parent layout whenever playback state changes
  useEffect(() => {
    onSummaryChange?.({
      isPlaying,
      title: active?.title ?? null,
    });
  }, [isPlaying, active, onSummaryChange]);

  // Keep HTML5 <audio> and Web Audio synth volume synchronized
  useEffect(() => {
    if (synthRef.current) {
      synthRef.current.setVolume(volume);
    }
    if (audioElRef.current) {
      audioElRef.current.volume = Math.max(0, Math.min(1, volume / 100));
    }
  }, [volume]);

  const playLocalTrack = useCallback(
    (track: LocalAudioTrack) => {
      stopAmbientSynth();
      setActive({
        kind: "local",
        id: track.id,
        title: track.title,
        subtitle: `Nhạc từ máy · ${track.sizeLabel}`,
        objectUrl: track.objectUrl,
      });

      const el = audioElRef.current;
      if (el) {
        el.src = track.objectUrl;
        el.volume = Math.max(0, Math.min(1, volume / 100));
        void el
          .play()
          .then(() => setIsPlaying(true))
          .catch(() => setIsPlaying(false));
      } else {
        setIsPlaying(true);
      }
    },
    [stopAmbientSynth, volume]
  );

  const playBuiltinTrack = useCallback(
    (track: AudioTrack) => {
      stopLocalAudio();
      stopAmbientSynth();
      setActive({
        kind: "builtin",
        id: track.id,
        title: track.title,
        subtitle: `${track.artist} · ${AUDIO_CATEGORY_LABELS[track.category]}`,
      });
      synthRef.current = createAmbientSynth(volume);
      setIsPlaying(true);
    },
    [stopAmbientSynth, stopLocalAudio, volume]
  );

  const playYouTubeLink = useCallback(
    (rawUrl: string, displayTitle?: string) => {
      setYoutubeError(null);
      const parsed = parseYouTubeUrl(rawUrl);
      if (!parsed.ok) {
        setYoutubeError(parsed.error);
        return;
      }
      stopLocalAudio();
      stopAmbientSynth();
      setActive({
        kind: "youtube",
        id: parsed.videoId,
        title: displayTitle?.trim() || "Nhạc YouTube cá nhân",
        subtitle: parsed.canonicalUrl,
        youtubeEmbedUrl: parsed.embedUrl,
      });
      setIsPlaying(true);
    },
    [stopAmbientSynth, stopLocalAudio]
  );

  const stopCompletely = useCallback(() => {
    stopLocalAudio();
    stopAmbientSynth();
    setActive(null);
    setIsPlaying(false);
  }, [stopAmbientSynth, stopLocalAudio]);

  const togglePlayPause = useCallback(() => {
    if (!active) {
      if (localTracks[0]) {
        playLocalTrack(localTracks[0]);
      } else if (tracks[0]) {
        playBuiltinTrack(tracks[0]);
      }
      return;
    }

    if (active.kind === "local") {
      const el = audioElRef.current;
      if (!el) return;
      if (isPlaying) {
        el.pause();
        setIsPlaying(false);
      } else {
        void el
          .play()
          .then(() => setIsPlaying(true))
          .catch(() => setIsPlaying(false));
      }
    } else if (active.kind === "builtin") {
      if (isPlaying) {
        stopAmbientSynth();
        setIsPlaying(false);
      } else {
        synthRef.current = createAmbientSynth(volume);
        setIsPlaying(true);
      }
    } else {
      setIsPlaying((prev) => !prev);
    }
  }, [
    active,
    isPlaying,
    localTracks,
    playBuiltinTrack,
    playLocalTrack,
    stopAmbientSynth,
    tracks,
    volume,
  ]);

  const stepLocalTrack = useCallback(
    (delta: number) => {
      if (localTracks.length === 0) return;
      const idx =
        active?.kind === "local"
          ? localTracks.findIndex((t) => t.id === active.id)
          : -1;
      const nextIdx =
        idx < 0
          ? 0
          : (idx + delta + localTracks.length) % localTracks.length;
      const next = localTracks[nextIdx];
      if (next) {
        playLocalTrack(next);
      }
    },
    [active, localTracks, playLocalTrack]
  );

  // Wire OS hardware media keys (Media Session API) for smooth keyboard/headset control
  useEffect(() => {
    if (
      typeof navigator === "undefined" ||
      !("mediaSession" in navigator) ||
      !active
    ) {
      return;
    }
    try {
      navigator.mediaSession.metadata = new MediaMetadata({
        title: active.title,
        artist: active.subtitle,
        album: "Daynook",
      });
      navigator.mediaSession.setActionHandler("play", () => {
        if (!isPlaying) togglePlayPause();
      });
      navigator.mediaSession.setActionHandler("pause", () => {
        if (isPlaying) togglePlayPause();
      });
      navigator.mediaSession.setActionHandler(
        "previoustrack",
        active.kind === "local" ? () => stepLocalTrack(-1) : null
      );
      navigator.mediaSession.setActionHandler(
        "nexttrack",
        active.kind === "local" ? () => stepLocalTrack(1) : null
      );
    } catch {
      // Ignore MediaSession errors in unsupported browsers
    }
  }, [active, isPlaying, stepLocalTrack, togglePlayPause]);

  function handleLocalFilesSelected(e: React.ChangeEvent<HTMLInputElement>) {
    const files = Array.from(e.target.files ?? []);
    if (files.length === 0) return;

    const added: LocalAudioTrack[] = files.map((file, idx) => ({
      id: `local-${Date.now()}-${idx}-${Math.random().toString(36).slice(2, 7)}`,
      title: stripExtension(file.name),
      objectUrl: URL.createObjectURL(file),
      sizeLabel: formatFileSize(file.size),
    }));

    setLocalTracks((prev) => [...prev, ...added]);
    if (!isPlaying && added[0]) {
      playLocalTrack(added[0]);
    }
    e.target.value = "";
  }

  function handleRemoveLocalTrack(track: LocalAudioTrack) {
    if (active?.kind === "local" && active.id === track.id) {
      stopCompletely();
    }
    URL.revokeObjectURL(track.objectUrl);
    setLocalTracks((prev) => prev.filter((t) => t.id !== track.id));
  }

  async function handleSaveYouTubeFavorite(e: React.FormEvent) {
    e.preventDefault();
    setYoutubeError(null);
    const parsed = parseYouTubeUrl(youtubeInput);
    if (!parsed.ok) {
      setYoutubeError(parsed.error);
      return;
    }

    const title = youtubeTitle.trim() || "Playlist YouTube yêu thích";
    setIsSavingFav(true);
    try {
      const created = await apiClient.audio.addFavorite({
        source_type: "youtube",
        youtube_url: parsed.canonicalUrl,
        custom_title: title,
      });
      setFavorites((prev) => [created, ...prev]);
      playYouTubeLink(parsed.canonicalUrl, title);
      setYoutubeInput("");
      setYoutubeTitle("");
    } catch (err) {
      setYoutubeError(
        err instanceof Error ? err.message : "Không thể lưu liên kết YouTube."
      );
    } finally {
      setIsSavingFav(false);
    }
  }

  async function handleToggleFavoriteTrack(track: AudioTrack) {
    const existing = favorites.find(
      (f) => f.source_type === "builtin" && f.audio_track_id === track.id
    );
    if (existing) {
      await apiClient.audio.deleteFavorite(existing.id);
      setFavorites((prev) => prev.filter((f) => f.id !== existing.id));
    } else {
      const created = await apiClient.audio.addFavorite({
        source_type: "builtin",
        audio_track_id: track.id,
        custom_title: track.title,
      });
      setFavorites((prev) => [created, ...prev]);
    }
  }

  async function handleDeleteFavorite(favId: string) {
    await apiClient.audio.deleteFavorite(favId);
    setFavorites((prev) => prev.filter((f) => f.id !== favId));
  }

  const filteredTracks = useMemo(() => {
    if (
      activeTab === "instrumental" ||
      activeTab === "vocals" ||
      activeTab === "mix"
    ) {
      return tracks.filter((t) => t.category === activeTab);
    }
    return [];
  }, [tracks, activeTab]);

  const favBuiltinIds = useMemo(
    () =>
      new Set(
        favorites
          .filter((f) => f.source_type === "builtin" && f.audio_track_id)
          .map((f) => f.audio_track_id as string)
      ),
    [favorites]
  );

  return (
    <>
      {/* Persistent hidden HTML5 audio engine for local device tracks */}
      <audio
        ref={audioElRef}
        loop={loopOne}
        onTimeUpdate={(e) => setCurrentTime(e.currentTarget.currentTime)}
        onLoadedMetadata={(e) =>
          setDuration(
            Number.isFinite(e.currentTarget.duration)
              ? e.currentTarget.duration
              : 0
          )
        }
        onEnded={() => {
          if (!loopOne) {
            if (localTracks.length > 1) {
              stepLocalTrack(1);
            } else {
              setIsPlaying(false);
            }
          }
        }}
        className="hidden"
      />

      {/* Persistent hidden YouTube IFrame when drawer is closed but YouTube is actively playing */}
      {!open &&
        active?.kind === "youtube" &&
        isPlaying &&
        isOnline &&
        active.youtubeEmbedUrl && (
          <iframe
            key={`bg-${active.youtubeEmbedUrl}`}
            src={active.youtubeEmbedUrl}
            title={active.title}
            allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
            className="pointer-events-none fixed h-0 w-0 overflow-hidden opacity-0"
          />
        )}

      {/* Slide-over Music Drawer (only visible when explicitly opened by user) */}
      {open && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Trình phát nhạc nền Daynook"
          className="fixed inset-0 z-50 flex justify-end bg-black/40"
          onClick={(e) => {
            if (e.target === e.currentTarget) onClose();
          }}
        >
          <div className="flex h-full w-full max-w-md flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-2xl">
            {/* Drawer Header */}
            <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
              <div className="flex items-center gap-2">
                <Music2 className="h-4 w-4 text-[var(--accent-primary)]" />
                <h2 className="text-base font-bold text-[var(--text-primary)]">
                  Nhạc nền tập trung
                </h2>
              </div>
              <div className="flex items-center gap-1.5">
                {active && (
                  <button
                    type="button"
                    onClick={stopCompletely}
                    title="Tắt hẳn trình phát nhạc"
                    className="inline-flex items-center gap-1 rounded-lg px-2 py-1 text-xs font-medium text-[var(--danger)] hover:bg-red-50"
                  >
                    <Square className="h-3 w-3" />
                    Tắt hẳn
                  </button>
                )}
                <button
                  type="button"
                  aria-label="Đóng bảng nhạc"
                  onClick={onClose}
                  className="rounded-lg p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>
            </div>

            {/* Now Playing Control Box */}
            <div className="border-b border-[var(--border-subtle)] bg-[var(--bg-muted)]/45 p-4 space-y-3">
              <div className="flex items-center justify-between gap-3">
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm font-bold text-[var(--text-primary)]">
                    {active ? active.title : "Chưa phát bài nào"}
                  </p>
                  <p className="truncate text-xs text-[var(--text-secondary)]">
                    {active
                      ? active.subtitle
                      : "Chọn nhạc từ máy tính, danh sách chill hoặc dán link YouTube."}
                  </p>
                </div>

                <div className="flex shrink-0 items-center gap-1">
                  {active?.kind === "local" && localTracks.length > 1 && (
                    <button
                      type="button"
                      aria-label="Bài trước"
                      onClick={() => stepLocalTrack(-1)}
                      className="rounded-lg p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-surface)]"
                    >
                      <SkipBack className="h-4 w-4" />
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={togglePlayPause}
                    aria-label={isPlaying ? "Tạm dừng" : "Phát nhạc"}
                    className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--accent-primary)] text-white hover:opacity-90"
                  >
                    {isPlaying ? (
                      <Pause className="h-4 w-4" />
                    ) : (
                      <Play className="h-4 w-4" />
                    )}
                  </button>
                  {active?.kind === "local" && localTracks.length > 1 && (
                    <button
                      type="button"
                      aria-label="Bài tiếp theo"
                      onClick={() => stepLocalTrack(1)}
                      className="rounded-lg p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-surface)]"
                    >
                      <SkipForward className="h-4 w-4" />
                    </button>
                  )}
                </div>
              </div>

              {/* Local Audio Seek Bar */}
              {active?.kind === "local" && duration > 0 && (
                <div className="flex items-center gap-2 text-[11px] text-[var(--text-secondary)] tabular-nums">
                  <span>{formatAudioDuration(currentTime)}</span>
                  <input
                    type="range"
                    aria-label="Tua nhạc"
                    min={0}
                    max={Math.floor(duration)}
                    value={Math.floor(currentTime)}
                    onChange={(e) => {
                      const next = Number(e.target.value);
                      setCurrentTime(next);
                      if (audioElRef.current) {
                        audioElRef.current.currentTime = next;
                      }
                    }}
                    className="flex-1 accent-[var(--accent-primary)]"
                  />
                  <span>{formatAudioDuration(duration)}</span>
                </div>
              )}

              {/* Volume & Loop Row */}
              <div className="flex items-center gap-2 text-xs text-[var(--text-secondary)]">
                <Volume2 className="h-3.5 w-3.5 shrink-0" />
                <input
                  type="range"
                  aria-label="Âm lượng nhạc nền"
                  min={0}
                  max={100}
                  value={volume}
                  onChange={(e) => setVolume(Number(e.target.value))}
                  className="flex-1 accent-[var(--accent-primary)]"
                />
                <span className="w-8 text-right tabular-nums">{volume}%</span>
                {active?.kind === "local" && (
                  <button
                    type="button"
                    onClick={() => setLoopOne((v) => !v)}
                    title={loopOne ? "Đang lặp lại 1 bài" : "Lặp lại 1 bài"}
                    className={`rounded-lg p-1 transition ${
                      loopOne
                        ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                        : "hover:bg-[var(--bg-surface)]"
                    }`}
                  >
                    <Repeat className="h-3.5 w-3.5" />
                  </button>
                )}
              </div>

              {/* Inline YouTube Player when visible */}
              {active?.kind === "youtube" && isPlaying && (
                <div className="overflow-hidden rounded-xl border border-[var(--border-subtle)] bg-black">
                  {!isOnline ? (
                    <div className="flex items-center gap-2 p-3 text-xs text-amber-300">
                      <WifiOff className="h-4 w-4 shrink-0" />
                      <span>Cần kết nối Internet để phát nhạc từ YouTube.</span>
                    </div>
                  ) : (
                    active.youtubeEmbedUrl && (
                      <iframe
                        key={`drawer-${active.youtubeEmbedUrl}`}
                        src={active.youtubeEmbedUrl}
                        title={active.title}
                        allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
                        className="aspect-video w-full"
                      />
                    )
                  )}
                </div>
              )}
            </div>

            {/* Category Tabs */}
            <div className="flex flex-wrap gap-1 border-b border-[var(--border-subtle)] px-4 py-2.5 text-xs">
              {(
                [
                  ["local", `Từ máy (${localTracks.length})`],
                  ["instrumental", "Không lời"],
                  ["vocals", "Có lời"],
                  ["mix", "Mix"],
                  ["favorites", `Yêu thích (${favorites.length})`],
                  ["youtube", "YouTube"],
                ] as const
              ).map(([tab, label]) => (
                <button
                  key={tab}
                  type="button"
                  onClick={() => setActiveTab(tab)}
                  className={`rounded-lg px-2.5 py-1.5 font-semibold transition ${
                    activeTab === tab
                      ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                      : "text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>

            {/* Tab Content Area */}
            <div className="flex-1 overflow-y-auto p-4 space-y-3">
              {/* Local Audio Files from Computer / Phone */}
              {activeTab === "local" && (
                <div className="space-y-3">
                  <input
                    ref={fileInputRef}
                    type="file"
                    accept="audio/*"
                    multiple
                    onChange={handleLocalFilesSelected}
                    className="hidden"
                  />
                  <button
                    type="button"
                    onClick={() => fileInputRef.current?.click()}
                    className="flex w-full items-center justify-center gap-2 rounded-xl border border-dashed border-[var(--accent-primary)] bg-[var(--accent-soft)]/50 px-4 py-3 text-xs font-semibold text-[var(--accent-primary)] transition hover:bg-[var(--accent-soft)]"
                  >
                    <FolderOpen className="h-4 w-4" />
                    Chọn file nhạc từ máy (.mp3, .m4a, .wav, .flac...)
                  </button>

                  <p className="text-[11px] leading-relaxed text-[var(--text-secondary)]">
                    Nhạc phát trực tiếp trên trình duyệt (không tải lên máy chủ, dùng được khi offline và hỗ trợ phím media trên bàn phím/tai nghe). Nếu bạn đang nghe Spotify hay ứng dụng khác trên máy, cứ đóng bảng này hoặc bấm &ldquo;Tắt hẳn&rdquo;.
                  </p>

                  {localTracks.length === 0 ? (
                    <p className="py-4 text-center text-xs text-[var(--text-secondary)]">
                      Chưa chọn bài nhạc nào từ máy tính.
                    </p>
                  ) : (
                    <div className="space-y-1.5">
                      {localTracks.map((track) => {
                        const isCurrent =
                          active?.kind === "local" && active.id === track.id;
                        return (
                          <div
                            key={track.id}
                            className={`flex items-center justify-between gap-2 rounded-xl px-3 py-2 text-xs ${
                              isCurrent
                                ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                                : "hover:bg-[var(--bg-muted)]/70"
                            }`}
                          >
                            <button
                              type="button"
                              onClick={() => playLocalTrack(track)}
                              className="min-w-0 flex-1 text-left"
                            >
                              <p className="truncate font-semibold">
                                {track.title}
                              </p>
                              <p className="text-[10px] opacity-75">
                                {track.sizeLabel}
                              </p>
                            </button>
                            <button
                              type="button"
                              aria-label={`Xóa ${track.title}`}
                              onClick={() => handleRemoveLocalTrack(track)}
                              className="rounded-lg p-1 text-[var(--text-secondary)] hover:text-[var(--danger)]"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                            </button>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>
              )}

              {/* Built-in Category Tracks */}
              {(activeTab === "instrumental" ||
                activeTab === "vocals" ||
                activeTab === "mix") && (
                <div className="space-y-1.5">
                  {filteredTracks.map((track) => {
                    const isCurrent =
                      active?.kind === "builtin" && active.id === track.id;
                    const isFav = favBuiltinIds.has(track.id);
                    return (
                      <div
                        key={track.id}
                        className={`flex items-center justify-between gap-2 rounded-xl px-3 py-2.5 text-xs ${
                          isCurrent
                            ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                            : "hover:bg-[var(--bg-muted)]/70"
                        }`}
                      >
                        <button
                          type="button"
                          onClick={() => playBuiltinTrack(track)}
                          className="min-w-0 flex-1 text-left"
                        >
                          <p className="truncate font-semibold">{track.title}</p>
                          <p className="truncate text-[10px] opacity-75">
                            {track.artist} ·{" "}
                            {formatAudioDuration(track.duration_seconds)}
                          </p>
                        </button>
                        <button
                          type="button"
                          aria-label={
                            isFav ? "Bỏ yêu thích" : "Thêm vào yêu thích"
                          }
                          onClick={() => void handleToggleFavoriteTrack(track)}
                          className="rounded-lg p-1 hover:bg-black/5"
                        >
                          <Heart
                            className={`h-3.5 w-3.5 ${
                              isFav
                                ? "fill-[var(--danger)] text-[var(--danger)]"
                                : "text-[var(--text-secondary)]"
                            }`}
                          />
                        </button>
                      </div>
                    );
                  })}
                  {filteredTracks.length === 0 && (
                    <p className="py-4 text-center text-xs text-[var(--text-secondary)]">
                      Chưa có bài hát trong danh mục này.
                    </p>
                  )}
                </div>
              )}

              {/* Favorites List */}
              {activeTab === "favorites" && (
                <div className="space-y-1.5">
                  {favorites.length === 0 ? (
                    <p className="py-4 text-center text-xs text-[var(--text-secondary)]">
                      Nhấn biểu tượng trái tim hoặc lưu link YouTube để tạo danh sách yêu thích.
                    </p>
                  ) : (
                    favorites.map((fav) => (
                      <div
                        key={fav.id}
                        className="flex items-center justify-between gap-2 rounded-xl px-3 py-2.5 text-xs hover:bg-[var(--bg-muted)]/70"
                      >
                        <button
                          type="button"
                          onClick={() => {
                            if (fav.source_type === "youtube" && fav.youtube_url) {
                              playYouTubeLink(fav.youtube_url, fav.custom_title);
                            } else if (fav.audio_track_id) {
                              const found = tracks.find(
                                (t) => t.id === fav.audio_track_id
                              );
                              if (found) playBuiltinTrack(found);
                            }
                          }}
                          className="min-w-0 flex-1 text-left"
                        >
                          <p className="truncate font-semibold text-[var(--text-primary)]">
                            {fav.custom_title}
                          </p>
                          <p className="truncate text-[10px] text-[var(--text-secondary)]">
                            {fav.source_type === "youtube"
                              ? "YouTube"
                              : "Nhạc tích hợp"}
                          </p>
                        </button>
                        <button
                          type="button"
                          aria-label={`Xóa ${fav.custom_title}`}
                          onClick={() => void handleDeleteFavorite(fav.id)}
                          className="rounded-lg p-1 text-[var(--text-secondary)] hover:text-[var(--danger)]"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    ))
                  )}
                </div>
              )}

              {/* YouTube Tab */}
              {activeTab === "youtube" && (
                <form
                  onSubmit={handleSaveYouTubeFavorite}
                  className="space-y-2.5 text-xs"
                >
                  {!isOnline && (
                    <p className="flex items-center gap-1.5 rounded-lg bg-amber-50 px-3 py-2 text-[11px] text-[var(--warning)]">
                      <WifiOff className="h-3.5 w-3.5 shrink-0" />
                      Cần kết nối Internet để phát YouTube.
                    </p>
                  )}
                  <input
                    type="url"
                    value={youtubeInput}
                    onChange={(e) => {
                      setYoutubeInput(e.target.value);
                      setYoutubeError(null);
                    }}
                    placeholder="Dán link https://youtu.be/... hoặc youtube.com/watch?v=..."
                    className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs outline-none focus:border-[var(--accent-primary)]"
                  />
                  <input
                    type="text"
                    maxLength={150}
                    value={youtubeTitle}
                    onChange={(e) => setYoutubeTitle(e.target.value)}
                    placeholder="Tên gợi nhớ (tùy chọn, VD: Lofi học bài)"
                    className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs outline-none focus:border-[var(--accent-primary)]"
                  />
                  {youtubeError && (
                    <p className="text-[11px] text-[var(--danger)]">
                      {youtubeError}
                    </p>
                  )}
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => playYouTubeLink(youtubeInput, youtubeTitle)}
                      className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-xl border border-[var(--border-subtle)] py-2 font-semibold text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                    >
                      <Youtube className="h-4 w-4 text-[var(--danger)]" />
                      Phát ngay
                    </button>
                    <button
                      type="submit"
                      disabled={isSavingFav}
                      className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-xl bg-[var(--accent-primary)] py-2 font-semibold text-white hover:opacity-90 disabled:opacity-50"
                    >
                      <Plus className="h-4 w-4" />
                      Lưu & Phát
                    </button>
                  </div>
                </form>
              )}
            </div>
          </div>
        </div>
      )}
    </>
  );
}
