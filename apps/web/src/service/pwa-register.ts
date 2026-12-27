"use client";

import { useEffect } from "react";

/**
 * Registers the Daynook PWA Service Worker once in supported browsers.
 * Never throws or blocks rendering on unsupported/private environments.
 */
export function usePwaRegister() {
  useEffect(() => {
    if (
      typeof window === "undefined" ||
      !("serviceWorker" in navigator) ||
      process.env.NODE_ENV === "test"
    ) {
      return;
    }

    const register = () => {
      void navigator.serviceWorker.register("/sw.js").catch(() => {
        // Ignore registration error in restricted environments
      });
    };

    if (document.readyState === "complete") {
      register();
    } else {
      window.addEventListener("load", register, { once: true });
      return () => window.removeEventListener("load", register);
    }
  }, []);
}
