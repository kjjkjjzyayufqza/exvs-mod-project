/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

/** characterparam `7D1A0ACF`: unit cost. Same field `GvsCostTab` writes. */
export const UNIT_COST_VALUE = 0x7d1a0acf;

/** characterparam `B7D5327E`: base maximum durability. */
export const BASE_MAX_DURABILITY = 0xb7d5327e;

/** System sound banks named in `gvsEditorTabs`. Locate only. */
export const SYSTEM_SOUND_BANKS = [
  0x26f6afd3, 0x2d33dda0, 0x7280ab47, 0x97759432, 0xb43a8c1a, 0xbb874eb3, 0xbffffe69, 0xc33dbc8c, 0xc8f8ceff, 0xdd9b88ba,
] as const;

/** character_list card image archives. Locate only. */
export const CARD_IMAGE_ARCHIVES = [0xe4e3753b, 0xc8cdb696, 0x11a659d4, 0x1cfe4c4f, 0x5edc5633, 0xb903f9ec] as const;
