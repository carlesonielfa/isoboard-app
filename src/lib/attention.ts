import { tick } from 'svelte';
import type {
  ConfigSnapshot,
  ProcessingProfileSnapshot,
  UpdateStatus,
} from '$lib/generated/bindings';

/** Sections that can ask for the user's attention with a `!` badge. */
export type AttentionSection = 'processing-profiles' | 'settings';

/** The place that resolves what a `!` badge points at. */
export type AttentionTarget =
  { kind: 'model-update'; profileId: string } | { kind: 'app-update' } | { kind: 'newer-config' };

/** A `!` badge: its tooltip and spoken reason, and where clicking it leads. */
export type Attention = { reason: string; target: AttentionTarget };

/** Whether a Profile has a newer model it can be updated to. */
export function profileHasModelUpdate(profile: ProcessingProfileSnapshot): boolean {
  return Boolean(profile.modelSettings?.update || profile.rulesModelSettings?.update);
}

/** The `!` badges to show in the navigation. */
export function sectionAttention(
  config: ConfigSnapshot,
  update: UpdateStatus,
): Partial<Record<AttentionSection, Attention>> {
  const attention: Partial<Record<AttentionSection, Attention>> = {};
  const { activeProfileId, profiles } = config.processing;
  const outdated = profiles.filter(profileHasModelUpdate);
  // Prefer the open Profile, so following the badge doesn't switch the capture Profile.
  const first = outdated.find((profile) => profile.id === activeProfileId) ?? outdated[0];
  if (first) {
    attention['processing-profiles'] = {
      reason:
        outdated.length === 1
          ? `A new model version is available for “${first.name}”`
          : `New model versions are available for ${outdated.length} Profiles`,
      target: { kind: 'model-update', profileId: first.id },
    };
  }
  if (update.status === 'ready') {
    attention.settings = {
      reason: `Version ${update.version} is ready to install`,
      target: { kind: 'app-update' },
    };
  } else if (config.newerConfigVersion !== null) {
    attention.settings = {
      reason: 'A newer isoboard saved these settings, so they are read-only',
      target: { kind: 'newer-config' },
    };
  }
  return attention;
}

/** The section that holds an attention target. */
export function attentionSection(target: AttentionTarget): AttentionSection {
  return target.kind === 'model-update' ? 'processing-profiles' : 'settings';
}

/**
 * Scrolls to the element marked `data-attention-target` for this target and
 * focuses it when it is a control. Call once its section is showing.
 */
export async function revealAttention(target: AttentionTarget): Promise<boolean> {
  await tick();
  await new Promise((resolve) => requestAnimationFrame(resolve));
  const scope =
    target.kind === 'model-update'
      ? document.getElementById(`profile-editor-${target.profileId}`)
      : document;
  const element = scope?.querySelector<HTMLElement>(`[data-attention-target="${target.kind}"]`);
  if (!element) return false;
  element.scrollIntoView({ block: 'center', behavior: 'instant' });
  if (element.matches('button, a[href], input, select, textarea')) {
    element.focus({ preventScroll: true });
  }
  return true;
}
