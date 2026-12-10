import type { AccessPrefs, LockAfter } from './types';

/** 锁定时机的全部取值；顺序即设置页下拉框的呈现顺序。 */
export const LOCK_AFTER_VALUES: readonly LockAfter[] = [
  'never',
  'restart',
  'tray',
  '1m',
  '5m',
  '15m',
  '30m',
  '1h',
  '4h',
];

export const DEFAULT_LOCK_AFTER: LockAfter = 'never';

/** 无操作时长档 → 毫秒；非时长档返回 `undefined`。 */
const IDLE_THRESHOLD_MS: Partial<Record<LockAfter, number>> = {
  '1m': 60_000,
  '5m': 300_000,
  '15m': 900_000,
  '30m': 1_800_000,
  '1h': 3_600_000,
  '4h': 14_400_000,
};

/** 未知取值退「从不锁定」——与后端加载归一化同一口径。 */
export function normalizeLockAfter(value: unknown): LockAfter {
  return typeof value === 'string' &&
    (LOCK_AFTER_VALUES as readonly string[]).includes(value)
    ? (value as LockAfter)
    : DEFAULT_LOCK_AFTER;
}

/** 时机对应的无操作阈值；`restart` / `tray` / `never` 没有阈值。 */
export function idleThresholdMs(lockAfter: LockAfter): number | null {
  return IDLE_THRESHOLD_MS[lockAfter] ?? null;
}

/** 密码已设置：哈希与盐都非空（缺一即视为未启用，与后端一致）。 */
export function isAccessEnabled(access: AccessPrefs | null | undefined): boolean {
  return Boolean(access?.passwordHash?.trim() && access?.salt?.trim());
}

/** 启动即锁定：仅「重启后」一档；时长档启动不锁。 */
export function shouldLockOnStart(access: AccessPrefs | null | undefined): boolean {
  return isAccessEnabled(access) && access?.lockAfter === 'restart';
}

/** 收进托盘即锁定：仅「收进托盘后」一档。 */
export function shouldLockOnTrayHide(access: AccessPrefs | null | undefined): boolean {
  return isAccessEnabled(access) && access?.lockAfter === 'tray';
}

/** 无操作是否已到阈值；非时长档或未设置密码时恒为 false。 */
export function shouldLockOnIdle(
  access: AccessPrefs | null | undefined,
  idleMs: number,
): boolean {
  if (!isAccessEnabled(access)) return false;
  const threshold = idleThresholdMs(access!.lockAfter);
  return threshold !== null && idleMs >= threshold;
}

/** 16 字节随机盐（小写十六进制，32 个字符）。 */
export function randomSalt(bytes = 16): string {
  const buffer = new Uint8Array(bytes);
  globalThis.crypto.getRandomValues(buffer);
  return Array.from(buffer, (b) => b.toString(16).padStart(2, '0')).join('');
}

/** SHA-256 的小写十六进制摘要。 */
export async function sha256Hex(text: string): Promise<string> {
  const digest = await globalThis.crypto.subtle.digest(
    'SHA-256',
    new TextEncoder().encode(text),
  );
  return Array.from(new Uint8Array(digest), (b) =>
    b.toString(16).padStart(2, '0'),
  ).join('');
}

/** 密码哈希：`sha256(salt + 密码)`；盐前置，避免同一密码得到同一摘要。 */
export function hashPassword(password: string, salt: string): Promise<string> {
  return sha256Hex(`${salt}${password}`);
}

/** 生成一组可直接落盘的密码记录。 */
export async function createPasswordRecord(
  password: string,
): Promise<{ passwordHash: string; salt: string }> {
  const salt = randomSalt();
  return { salt, passwordHash: await hashPassword(password, salt) };
}

/** 校验密码；逐字符比较，长度不同直接失败。 */
export async function verifyPassword(
  password: string,
  salt: string,
  passwordHash: string,
): Promise<boolean> {
  const actual = await hashPassword(password, salt);
  const expected = passwordHash.toLowerCase();
  if (actual.length !== expected.length) return false;
  let diff = 0;
  for (let i = 0; i < actual.length; i += 1) {
    diff |= actual.charCodeAt(i) ^ expected.charCodeAt(i);
  }
  return diff === 0;
}
