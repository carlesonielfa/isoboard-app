import { platformDocsLinks, type PlatformDocsLinks } from '$lib/docs-links';
import type { WindowPresentationCapabilities } from '$lib/window-presentation';
import { getWindowPresentationCapabilities } from '$lib/window-presentation';

/** Words in displayed copy that name operating-system places and controls. */
export type PlatformTerms = {
  /** The operating system, as in “Waiting for macOS…”. */
  system: string;
  /** The app that holds privacy and notification settings. */
  settingsApp: string;
  /** Where the status icon lives. */
  tray: string;
  /** The screen capture access, as the system names it. */
  screenCapture: string;
  /** The header corner that holds the Capture button. */
  captureButtonCorner: string;
  /** How to reach the bundled legal documents without the app. */
  legalFolder: string;
  /** Help for the settings that differ by operating system. */
  help: PlatformDocsLinks;
};

const macos: PlatformTerms = {
  system: 'macOS',
  settingsApp: 'System Settings',
  tray: 'menu bar',
  screenCapture: 'Screen Recording',
  captureButtonCorner: 'top-right',
  legalFolder:
    'In Finder, right-click isoboard.app, choose Show Package Contents, then open Contents/Resources/legal.',
  help: platformDocsLinks.macos,
};

const windows: PlatformTerms = {
  system: 'Windows',
  settingsApp: 'Settings',
  tray: 'system tray',
  screenCapture: 'Screen capture',
  captureButtonCorner: 'top-left',
  legalFolder: 'Open the legal folder in the isoboard installation folder.',
  help: platformDocsLinks.windows,
};

const linux: PlatformTerms = {
  ...windows,
  system: 'your system',
  settingsApp: 'system settings',
};

export function platformTermsFor(capabilities: WindowPresentationCapabilities): PlatformTerms {
  const terms =
    capabilities.shortcutPresentationPlatform === 'windows'
      ? windows
      : capabilities.shortcutPresentationPlatform === 'linux'
        ? linux
        : macos;
  // The header puts its actions opposite the window controls.
  const captureButtonCorner = capabilities.customWindowControls ? 'top-left' : 'top-right';
  return { ...terms, captureButtonCorner };
}

/** The current platform's terms. macOS terms until the desktop app answers. */
export const platformTerms = $state<PlatformTerms>({ ...macos });

let loading: Promise<void> | undefined;

/** Loads the platform's terms once; later calls reuse the first load. */
export function loadPlatformTerms(): Promise<void> {
  loading ??= getWindowPresentationCapabilities()
    .then((capabilities) => {
      Object.assign(platformTerms, platformTermsFor(capabilities));
    })
    .catch(() => {
      loading = undefined;
    });
  return loading;
}
