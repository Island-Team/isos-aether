// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import { CameraControl, integrateCamera } from '@/components/isos/monitor/VisionCanvas';
const api = vi.hoisted(() => ({ request: vi.fn() }));
vi.mock('@/services/isos/api-client', async (original) => ({
  ...(await original<typeof import('@/services/isos/api-client')>()),
  ...api,
}));
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});
it('normalizes diagonal movement and clamps suspended frame time', () => {
  const pose = { position: [0, 0, 0] as [number, number, number], yaw_deg: 0, pitch_deg: 0 };
  const straight = integrateCamera(pose, new Set(['KeyW']), 0.05, 2);
  const diagonal = integrateCamera(pose, new Set(['KeyW', 'KeyD']), 20, 2);
  expect(Math.hypot(...diagonal.position)).toBeCloseTo(Math.hypot(...straight.position));
  expect(
    integrateCamera({ ...pose, yaw_deg: 90 }, new Set(['KeyW']), 0.05, 2).position[1],
  ).toBeCloseTo(0.1);
});
it.each([false, true, 'denied'])(
  'coordinates delayed capture %s and releases on Escape without reacquiring',
  async (delayed) => {
    api.request.mockClear();
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    let locked: Element | null = null;
    Object.defineProperty(document, 'pointerLockElement', {
      configurable: true,
      get: () => locked,
    });
    Object.defineProperty(document, 'exitPointerLock', {
      configurable: true,
      value: vi.fn(() => {
        locked = null;
        document.dispatchEvent(new Event('pointerlockchange'));
      }),
    });
    Object.defineProperty(HTMLElement.prototype, 'requestPointerLock', {
      configurable: true,
      value: function (this: HTMLElement) {
        if (delayed === 'denied') throw new Error('Capture denied');
        if (!delayed) {
          locked = this;
          document.dispatchEvent(new Event('pointerlockchange'));
        }
      },
    });
    api.request.mockImplementation(async (_path, _method, body) => ({
      position: [0, 0, 1],
      yaw_deg: 0,
      pitch_deg: 0,
      session_id: body.session_id,
      sequence: body.sequence,
      lease_ms: 3000,
      max_rate_hz: 30,
    }));
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    await act(async () =>
      root.render(
        <CameraControl
          lang="en"
          capability={{
            mode: 'free_fly',
            control_node: 'isos/ui/control/free_camera',
            ingress_path: 'eos/primary/interface/ingress/free_camera',
            position_limit: 1000,
            pitch_limit_deg: 89,
            default_speed: 2,
            max_speed: 10,
            max_rate_hz: 30,
            lease_ms: 3000,
          }}
          runId="run"
          revision="revision"
          uiPath="monitor"
          sourcePath="camera"
        >
          <span>Frame</span>
        </CameraControl>,
      ),
    );
    await act(async () => container.querySelector('button')!.click());
    if (delayed === true) {
      expect(container.textContent).not.toContain('Release control');
      await act(async () => {
        locked = container.querySelector('.camera-control');
        document.dispatchEvent(new Event('pointerlockchange'));
      });
    }
    expect(container.textContent).toContain('Release control');
    if (delayed === 'denied') expect(container.textContent).toContain('Drag to look');
    await act(async () => document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })));
    expect(locked).toBeNull();
    expect(api.request.mock.calls.map((call) => call[2].operation)).toEqual(['acquire', 'release']);
    expect(api.request.mock.calls.map((call) => call[2].control_node)).toEqual([
      'isos/ui/control/free_camera',
      'isos/ui/control/free_camera',
    ]);
    await act(async () => root.unmount());
    container.remove();
  },
);
it('mouse up looks up and forward movement follows that view without a Y inversion', async () => {
  api.request.mockClear();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  let locked: Element | null = null;
  let frame: FrameRequestCallback | undefined;
  vi.stubGlobal(
    'requestAnimationFrame',
    vi.fn((callback: FrameRequestCallback) => {
      frame = callback;
      return 1;
    }),
  );
  vi.stubGlobal('cancelAnimationFrame', vi.fn());
  Object.defineProperty(document, 'pointerLockElement', { configurable: true, get: () => locked });
  Object.defineProperty(document, 'exitPointerLock', {
    configurable: true,
    value: () => {
      locked = null;
    },
  });
  Object.defineProperty(HTMLElement.prototype, 'requestPointerLock', {
    configurable: true,
    value: function (this: HTMLElement) {
      locked = this;
      document.dispatchEvent(new Event('pointerlockchange'));
    },
  });
  api.request.mockImplementation(async (_path, _method, body) => ({
    position: body.position || [0, 0, 0],
    yaw_deg: body.yaw_deg || 0,
    pitch_deg: body.pitch_deg || 0,
    session_id: body.session_id,
    sequence: body.sequence,
    lease_ms: 3000,
    max_rate_hz: 30,
  }));
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(
      <CameraControl
        lang="en"
        capability={{
          mode: 'free_fly',
          control_node: 'isos/ui/control/free_camera',
          ingress_path: 'eos/primary/interface/ingress/free_camera',
          position_limit: 1000,
          pitch_limit_deg: 89,
          default_speed: 2,
          max_speed: 10,
          max_rate_hz: 30,
          lease_ms: 3000,
        }}
        runId="run"
        revision="revision"
        uiPath="monitor"
        sourcePath="camera"
      >
        <span>Frame</span>
      </CameraControl>,
    ),
  );
  await act(async () => container.querySelector('button')!.click());
  const movement = new MouseEvent('mousemove');
  Object.defineProperties(movement, { movementX: { value: 10 }, movementY: { value: -10 } });
  const now = performance.now() + 1000;
  await act(async () => {
    document.dispatchEvent(movement);
    document.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyW' }));
    frame!(now);
  });
  await act(async () => frame!(now + 50));
  const pose = api.request.mock.calls.filter((call) => call[2].operation === 'pose').at(-1)![2];
  expect(pose.pitch_deg).toBeGreaterThan(0);
  expect(pose.yaw_deg).toBeLessThan(0);
  expect(pose.position[0]).toBeGreaterThan(0);
  expect(pose.position[1]).toBeLessThan(0);
  expect(pose.position[2]).toBeGreaterThan(0);
  await act(async () => root.unmount());
  container.remove();
});
