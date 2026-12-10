import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_LOCK_AFTER,
  createPasswordRecord,
  hashPassword,
  idleThresholdMs,
  isAccessEnabled,
  normalizeLockAfter,
  randomSalt,
  shouldLockOnIdle,
  shouldLockOnStart,
  shouldLockOnTrayHide,
  verifyPassword,
} from './accessLock.ts';

const enabled = (lockAfter) => ({ passwordHash: 'abc', salt: 'def', lockAfter });

test('normalizes unknown lock timing values back to never', () => {
  assert.equal(normalizeLockAfter('yearly'), 'never');
  assert.equal(normalizeLockAfter(null), 'never');
  assert.equal(normalizeLockAfter(42), 'never');
  assert.equal(normalizeLockAfter('1m'), '1m');
  assert.equal(normalizeLockAfter('4h'), '4h');
  assert.equal(DEFAULT_LOCK_AFTER, 'never');
});

test('maps idle timing options to thresholds and leaves event triggers without one', () => {
  assert.equal(idleThresholdMs('never'), null);
  assert.equal(idleThresholdMs('restart'), null);
  assert.equal(idleThresholdMs('tray'), null);
  assert.equal(idleThresholdMs('1m'), 60_000);
  assert.equal(idleThresholdMs('5m'), 300_000);
  assert.equal(idleThresholdMs('15m'), 900_000);
  assert.equal(idleThresholdMs('30m'), 1_800_000);
  assert.equal(idleThresholdMs('1h'), 3_600_000);
  assert.equal(idleThresholdMs('4h'), 14_400_000);
});

test('treats a password as disabled unless both hash and salt are present', () => {
  assert.equal(isAccessEnabled(null), false);
  assert.equal(isAccessEnabled({ passwordHash: null, salt: null, lockAfter: 'never' }), false);
  assert.equal(isAccessEnabled({ passwordHash: 'h', salt: '', lockAfter: 'never' }), false);
  assert.equal(isAccessEnabled({ passwordHash: '  ', salt: 's', lockAfter: 'never' }), false);
  assert.equal(isAccessEnabled(enabled('never')), true);
});

test('decides startup and tray-hide locking only for their own modes', () => {
  assert.equal(shouldLockOnStart(enabled('restart')), true);
  assert.equal(shouldLockOnStart(enabled('tray')), false);
  assert.equal(shouldLockOnStart(enabled('1m')), false);
  assert.equal(shouldLockOnStart({ passwordHash: null, salt: null, lockAfter: 'restart' }), false);

  assert.equal(shouldLockOnTrayHide(enabled('tray')), true);
  assert.equal(shouldLockOnTrayHide(enabled('restart')), false);
  assert.equal(shouldLockOnTrayHide(enabled('1m')), false);
});

test('idle locking respects the threshold boundary and ignores non-duration modes', () => {
  assert.equal(shouldLockOnIdle(enabled('1m'), 59_999), false);
  assert.equal(shouldLockOnIdle(enabled('1m'), 60_000), true);
  assert.equal(shouldLockOnIdle(enabled('4h'), 14_399_999), false);
  assert.equal(shouldLockOnIdle(enabled('4h'), 14_400_000), true);
  assert.equal(shouldLockOnIdle(enabled('never'), 99_999_999), false);
  assert.equal(shouldLockOnIdle(enabled('restart'), 99_999_999), false);
  assert.equal(
    shouldLockOnIdle({ passwordHash: null, salt: null, lockAfter: '1m' }, 99_999_999),
    false,
  );
});

test('hashes and verifies a password with a random salt', async () => {
  const record = await createPasswordRecord('open sesame');
  assert.equal(record.salt.length, 32);
  assert.match(record.salt, /^[0-9a-f]+$/);
  assert.equal(record.passwordHash.length, 64);
  assert.match(record.passwordHash, /^[0-9a-f]+$/);

  assert.equal(await verifyPassword('open sesame', record.salt, record.passwordHash), true);
  assert.equal(await verifyPassword('open sesamf', record.salt, record.passwordHash), false);
  assert.equal(await verifyPassword('open sesame', record.salt, 'deadbeef'), false);
});

test('same password with different salts produces different hashes', async () => {
  const first = await createPasswordRecord('same');
  const second = await createPasswordRecord('same');
  assert.notEqual(first.salt, second.salt);
  assert.notEqual(first.passwordHash, second.passwordHash);
  assert.equal(await hashPassword('same', first.salt), first.passwordHash);
});

test('random salts are unique enough and hex shaped', () => {
  const salts = new Set(Array.from({ length: 32 }, () => randomSalt()));
  assert.equal(salts.size, 32);
  for (const salt of salts) {
    assert.equal(salt.length, 32);
    assert.match(salt, /^[0-9a-f]+$/);
  }
});
