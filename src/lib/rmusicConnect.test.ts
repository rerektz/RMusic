import { describe, expect, it } from 'vitest';
import { extractDevicesFromPresence, getMyDeviceInfo } from './rmusicConnect';

describe('rmusicConnect', () => {
  it('generates and persists stable device info', () => {
    const a = getMyDeviceInfo();
    const b = getMyDeviceInfo();
    expect(a.deviceId).toBe(b.deviceId);
    expect(['desktop', 'mobile']).toContain(a.deviceType);
    expect(a.deviceName.length).toBeGreaterThan(0);
  });

  it('extracts and deduplicates devices by latest updatedAt', () => {
    const devices = extractDevicesFromPresence({
      dev_1: [
        { deviceId: 'dev_1', deviceName: 'Windows PC', deviceType: 'desktop', isPlaying: false, updatedAt: 100 },
        { deviceId: 'dev_1', deviceName: 'Windows PC', deviceType: 'desktop', isPlaying: true, trackTitle: 'Song A', updatedAt: 200 },
      ],
      dev_2: [
        { deviceId: 'dev_2', deviceName: 'Android Phone', deviceType: 'mobile', isPlaying: false, updatedAt: 300 },
      ],
    });
    expect(devices).toHaveLength(2);
    expect(devices[0].deviceId).toBe('dev_2');
    expect(devices[1].isPlaying).toBe(true);
    expect(devices[1].trackTitle).toBe('Song A');
  });
});
