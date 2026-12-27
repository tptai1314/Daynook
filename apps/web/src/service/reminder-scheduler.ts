"use client";

import { useEffect, useRef, useState } from "react";

import { getLocalDateIso } from "@/domain/task";
import type { Task } from "@/repository/api-client";

export interface DueReminderAlert {
  key: string;
  taskId: string;
  title: string;
  dueTime: string;
  reminderMinutes: number;
}

/**
 * Computes tasks whose pre-task reminder window (5/10/15/30 min before `due_time`)
 * is currently active for `todayIso`, skipping already-notified keys.
 */
export function computeDueReminders(
  tasks: Task[],
  todayIso: string,
  now: Date,
  alreadyNotifiedKeys: Set<string>
): DueReminderAlert[] {
  const alerts: DueReminderAlert[] = [];
  const nowMinutes = now.getHours() * 60 + now.getMinutes();

  for (const task of tasks) {
    if (
      task.is_completed ||
      task.scheduled_date !== todayIso ||
      !task.due_time ||
      !task.reminder_minutes
    ) {
      continue;
    }

    const parts = task.due_time.split(":").map(Number);
    const dueHour = parts[0];
    const dueMin = parts[1];
    if (dueHour === undefined || dueMin === undefined || Number.isNaN(dueHour) || Number.isNaN(dueMin)) {
      continue;
    }

    const dueTotalMinutes = dueHour * 60 + dueMin;
    const triggerTotalMinutes = dueTotalMinutes - task.reminder_minutes;

    if (nowMinutes >= triggerTotalMinutes && nowMinutes < dueTotalMinutes) {
      const key = `${task.id}:${task.scheduled_date}:${task.due_time}:${task.reminder_minutes}`;
      if (!alreadyNotifiedKeys.has(key)) {
        alerts.push({
          key,
          taskId: task.id,
          title: task.title,
          dueTime: task.due_time,
          reminderMinutes: task.reminder_minutes,
        });
      }
    }
  }

  return alerts;
}

export async function requestBrowserNotificationPermission(): Promise<
  NotificationPermission | "unsupported"
> {
  if (typeof window === "undefined" || !("Notification" in window)) {
    return "unsupported";
  }
  if (Notification.permission === "granted") {
    return "granted";
  }
  return Notification.requestPermission();
}

export function useTaskReminders(tasks: Task[]) {
  const notifiedRef = useRef<Set<string>>(new Set());
  const [activeAlerts, setActiveAlerts] = useState<DueReminderAlert[]>([]);

  useEffect(() => {
    function scan() {
      const now = new Date();
      const todayIso = getLocalDateIso(now);
      const due = computeDueReminders(tasks, todayIso, now, notifiedRef.current);
      if (due.length === 0) {
        return;
      }

      for (const alert of due) {
        notifiedRef.current.add(alert.key);
        if (
          typeof window !== "undefined" &&
          "Notification" in window &&
          Notification.permission === "granted"
        ) {
          try {
            new Notification(`Nhắc việc Daynook (${alert.dueTime})`, {
              body: `Còn ${alert.reminderMinutes} phút nữa tới: ${alert.title}`,
            });
          } catch {
            // Fall back silently to in-app alert banner
          }
        }
      }

      setActiveAlerts((prev) => [...due, ...prev].slice(0, 3));
    }

    scan();
    const interval = setInterval(scan, 20_000);
    return () => clearInterval(interval);
  }, [tasks]);

  function dismissAlert(key: string) {
    setActiveAlerts((prev) => prev.filter((a) => a.key !== key));
  }

  return {
    activeAlerts,
    dismissAlert,
  };
}
