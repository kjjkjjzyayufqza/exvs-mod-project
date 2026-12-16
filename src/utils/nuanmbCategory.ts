import { parseMotionClipFileName } from "@/components/ssbh-model-preview/components/motionClipPathGroups";

// Adapted from 3Gold923's PR #1 (0748c342), plan.ts. Only its NUANMB
// classification and duplicate-basename policy apply; never rewrite the tree.
const categories: [string, RegExp][] = [
  ["Movement/Idle", /^kamae2?$/],
  ["Movement/Run", /^run(?:bgn|start|loop|end)$/],
  ["Movement/BD", /^boost(?:bgn|loop|end)$/],
  ["Movement/Step", /^(?:45)?step(?:bgn|end|barq|zero)$/],
  ["Movement/Jump", /^(?:jump(?:bgn|bstrise|bsttop)|dashjump(?:bgn|rise|top))$/],
  ["Movement/Fall", /^jumpbstfall$/],
  ["Movement/Land", /^land(?:short|long|boost)$/],
  ["Movement", /^dash(?:bgn|loop|end)$/],
  ["Skill/Guard", /^(?:\d+)?(?:ex)?guard(?:[ab]?(?:bgn|loop|end)|hit(?:bk(?:[ab]|orz)?|back))$/],
  ["Skill/UpperBody", /^(?:\d+)?aiming(?:main|sub|grenade|beam|missile|mg|charge)\w*$/],
  ["Hit/Basic", /^(?:upperhit|middlehit|lowerhit|offsetlhit|offsetrhit)$/],
  ["Hit/Knockback", /^(?:knockhit|knockup|pushback|blowloop|pratfall|stomp|wallhit)$/],
  ["Hit/Launch", /^(?:(?:horizon|vertical|slant)(?:hit|loop|fall)|rotatefall|fallloop)$/],
  ["Hit/SpinAndRoll", /^(?:spin(?:hit|loop|fall|down)(?:flp)?|[xyz]roll(?:hit(?:lf|rt)?|loop|down))$/],
  ["Hit/DownAndRecovery", /^(?:down|downhit|bound|glideloop|stabilize|stand)$/],
  ["Hit/StunAndRestraint", /^(?:stunloop|stundown|stunrecover|restricthit|restrictloop|lifthit|liftloop)$/],
  ["Hit/Special", /^(?:20headgrab|45mdmg|attackhitbk|continuihithrzn|continuihitvtcl|dainoji|godstan)$/],
];

// Classification is display/storage policy only. Never use a simplified name to bind an OB entry.
export function nuanmbCategory(name: string): string {
  const stem = name.replace(/\.nuanmb$/i, "").toLowerCase().replace(/_+$/, "");
  const parsed = parseMotionClipFileName(stem);
  const action = parsed.source ? parsed.remainder : stem;
  const match = /(?:^|_)([^_]+)_[^_]+_(?:gnd|air|hov)(?:_(?:fr|bk|lf|rt|up|lw|dn|fra|frb|lt))?$/.exec(action);
  if (match) {
    const folder = categories.find(([, pattern]) => pattern.test(match[1]))?.[0];
    if (folder) return folder;
  }
  if (stem.startsWith("001hito_000common_000common_")) return "Hit/Unclassified";
  // Match the old workbench's full-body default only for a recognizable OB action.
  // The original file name, references and OB binding do not depend on this guess.
  const obAction = match && (parsed.source || /^\d/.test(match[1]) || /_(sht|stk)_/.test(action));
  return obAction ? "Skill/FullBody" : "Unclassified";
}
