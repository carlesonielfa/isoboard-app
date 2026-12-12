/// <reference types="bun-types" />

import { describe, expect, test } from 'bun:test';
import { sectionAttention } from '../src/lib/attention';
import { processingProfileSnapshotFromDraft } from '../src/lib/processing-profile-state';
import type { ConfigSnapshot, ProcessingProfileSnapshot } from '../src/lib/generated/bindings';

function config(
  profiles: ProcessingProfileSnapshot[],
  newerConfigVersion: number | null = null,
): ConfigSnapshot {
  return {
    version: 1,
    captureBindings: [],
    openShortcut: 'CommandOrControl+Alt+KeyZ',
    uiMode: 'basic',
    soundsEnabled: true,
    keepHistoryOriginals: true,
    preferCpuInference: false,
    automaticUpdateChecks: true,
    overlayEnabled: true,
    overlayPosition: 'bottom_center',
    configPath: 'config.toml',
    unknownSettings: [],
    newerConfigVersion,
    processing: {
      activeProfileId: 'default',
      profiles,
      promptTemplateDefaults: { conversion: '', postprocessing: '' },
    },
    inference: { providers: [] },
    revision: 1,
    registered: true,
    registrationError: null,
    lastError: null,
  };
}

const plain = processingProfileSnapshotFromDraft('default');
const offered: ProcessingProfileSnapshot = {
  ...processingProfileSnapshotFromDraft('profile-1'),
  name: 'Accurate',
  rulesModelSettings: {
    provider: 'openai_api',
    model: 'gpt-old',
    options: null,
    update: 'gpt-new',
  },
};

describe('attention badges', () => {
  test('flag Profiles with a model update and Settings with a ready app update', () => {
    expect(sectionAttention(config([plain]), { status: 'upToDate' })).toEqual({});
    expect(
      sectionAttention(config([plain, offered]), { status: 'ready', version: '1.3.0' }),
    ).toEqual({
      'processing-profiles': {
        reason: 'A new model version is available for “Accurate”',
        target: { kind: 'model-update', profileId: 'profile-1' },
      },
      settings: {
        reason: 'Version 1.3.0 is ready to install',
        target: { kind: 'app-update' },
      },
    });
  });

  test('lead to the open Profile first when several have updates', () => {
    const open = { ...offered, id: 'default', name: 'Default' };
    const attention = sectionAttention(config([offered, open]), { status: 'upToDate' });
    expect(attention['processing-profiles']).toEqual({
      reason: 'New model versions are available for 2 Profiles',
      target: { kind: 'model-update', profileId: 'default' },
    });
  });

  test('flag Settings when a newer isoboard saved the file', () => {
    expect(
      sectionAttention(config([plain], 2), { status: 'downloading', version: '1.3.0' }),
    ).toEqual({
      settings: {
        reason: 'A newer isoboard saved these settings, so they are read-only',
        target: { kind: 'newer-config' },
      },
    });
  });
});
