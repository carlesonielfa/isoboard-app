import { getCurrentWindow } from '@tauri-apps/api/window';
import { isTauri } from '@tauri-apps/api/core';
import { commands } from '$lib/ipc';
import type { PresentationCapabilities } from '$lib/generated/bindings';

export type WindowPresentationCapabilities = PresentationCapabilities;

const browserCapabilities: WindowPresentationCapabilities = {
  nativeBackdrop: false,
  customScrollbars: false,
  customWindowControls: false,
  customWindowShape: false,
  shortcutPresentationPlatform: 'generic',
};

let capabilitiesPromise: Promise<WindowPresentationCapabilities> | undefined;

export async function getWindowPresentationCapabilities(): Promise<WindowPresentationCapabilities> {
  if (!isTauri()) return browserCapabilities;
  capabilitiesPromise ??= commands.getWindowPresentationCapabilities().catch((error) => {
    capabilitiesPromise = undefined;
    throw error;
  });
  return capabilitiesPromise;
}

export async function hideMainWindowForCapture(): Promise<void> {
  await getCurrentWindow().hide();
}

/** Calls `onChange` with the window's maximized state now and whenever it changes. */
export function watchMaximized(onChange: (maximized: boolean) => void): () => void {
  if (!isTauri()) return () => {};
  const appWindow = getCurrentWindow();
  let active = true;
  let unlisten: (() => void) | undefined;
  const refresh = () =>
    appWindow
      .isMaximized()
      .then((maximized) => {
        if (active) onChange(maximized);
      })
      .catch(() => {
        // Keep the last known state.
      });

  void refresh();
  void appWindow
    .onResized(() => void refresh())
    .then((stop) => {
      if (active) unlisten = stop;
      else stop();
    });
  return () => {
    active = false;
    unlisten?.();
  };
}

export async function getTitlebarControlsCenterY(): Promise<number | null> {
  if (!isTauri()) return null;
  return commands.getTitlebarControlsCenterY();
}

export async function restoreMainWindowAfterCaptureFailure(): Promise<void> {
  await commands.showMainWindow();
}
