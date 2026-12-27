import type { Metadata } from "next";
import { Be_Vietnam_Pro, Playpen_Sans } from "next/font/google";

import { Providers } from "@/service/providers";
import "./globals.css";

const playpenSans = Playpen_Sans({
  subsets: ["vietnamese", "latin"],
  weight: ["400", "500", "600", "700"],
  variable: "--font-sketch",
  display: "swap",
});

const beVietnamPro = Be_Vietnam_Pro({
  subsets: ["vietnamese", "latin"],
  weight: ["400", "500", "600", "700"],
  variable: "--font-clean",
  display: "swap",
});

export const metadata: Metadata = {
  title: "Daynook — Sổ Tay Năng Suất Cá Nhân Tất Cả Trong Một",
  description:
    "Quản lý công việc hằng ngày, mục tiêu, thói quen, kế hoạch tuần/năm, tập trung sâu Pomodoro và thống kê năng suất trên một không gian sổ tay tinh gọn.",
  manifest: "/manifest.webmanifest",
  appleWebApp: {
    capable: true,
    statusBarStyle: "default",
    title: "Daynook",
  },
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html
      lang="vi"
      data-aesthetic="hand-drawn"
      data-palette="bamboo-green"
      data-theme="light"
      className={`${playpenSans.variable} ${beVietnamPro.variable}`}
      suppressHydrationWarning
    >
      <body className="min-h-screen antialiased">
        <Providers>{children}</Providers>
      </body>
    </html>
  );
}
