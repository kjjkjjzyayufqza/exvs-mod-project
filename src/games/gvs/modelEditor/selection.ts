/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

export type SessionRole = "chara" | "effect" | "sound";

export interface SessionPick {
  role: SessionRole;
  index: number;
}

export interface GroupIndexes {
  model: number | null;
  param: number | null;
  motion: number | null;
}

/** First file index of each writable group. Used once, when the bundle loads. */
export function firstGroupIndexes(members: readonly { index: number; group: string }[]): GroupIndexes {
  const indexes: GroupIndexes = { model: null, param: null, motion: null };
  for (const member of members) {
    if (member.group === "model" && indexes.model === null) indexes.model = member.index;
    else if (member.group === "param" && indexes.param === null) indexes.param = member.index;
    else if (member.group === "motion" && indexes.motion === null) indexes.motion = member.index;
  }
  return indexes;
}
