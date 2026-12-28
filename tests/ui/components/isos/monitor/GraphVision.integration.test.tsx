// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { defaultPreferences } from '@/components/isos/preferences';
import type { NodeGraph } from '@/services/isos/node-graph';
import type { ProcessStatus } from '@/services/isos/deployment';
import { GraphVision } from '@/components/isos/monitor/GraphVision';
vi.mock('@/components/isos/monitor/IsosLogsPanel', () => ({
  IsosLogsPanel: ({ visible }: { visible: boolean }) => <div role="log" data-visible={visible} />,
}));
const revision = 'a'.repeat(64);
const binding = {
  monitor_path: 'isos/ui/monitor/front',
  transfer_path: 'eos/primary/hardware/camera/front',
  source_path: 'eos/primary/hardware/camera/front',
  label: 'Front',
  interval_ms: 200,
};
const monitorProps = {
  preferences: defaultPreferences(),
  onChange: () => undefined,
};
const graph = {
  version: '0.2.2',
  robot: { id: 'r', name: 'R' },
  cores: {
    isos: {
      layers: {
        ui: {
          groups: {
            monitor: {
              nodes: {
                front: {
                  id: 'front',
                  node_type: 'isos.ui.monitor.camera@v0.2',
                  label: 'Front',
                  description: '',
                },
              },
            },
          },
        },
      },
    },
  },
} as NodeGraph;
function packet(
  frame: {
    sample: {
      source_time_ns: number;
      clock: string;
      sequence: number;
      frame_id: string;
    };
    width_px: number;
    height_px: number;
    encoding: string;
    data: string;
  },
  outputSequence: number,
): ArrayBuffer {
  const header = new TextEncoder().encode(
    JSON.stringify({
      op: 'frame',
      run_id: 'run-1',
      revision,
      monitor_path: binding.monitor_path,
      transfer_path: binding.transfer_path,
      source_path: binding.source_path,
      output_sequence: outputSequence,
      sample: frame.sample,
      width_px: frame.width_px,
      height_px: frame.height_px,
      encoding: frame.encoding,
    }),
  );
  const jpeg = Uint8Array.from(atob(frame.data), (char) => char.charCodeAt(0));
  const bytes = new Uint8Array(4 + header.length + jpeg.length);
  new DataView(bytes.buffer).setUint32(0, header.length, false);
  bytes.set(header, 4);
  bytes.set(jpeg, 4 + header.length);
  return bytes.buffer;
}
const status: ProcessStatus = {
  schema_version: '1.0.0',
  state: 'running',
  run_id_state: 'known',
  run_id: 'run-1',
  active_revision: revision,
  saved_revision: revision,
  processes: [],
};
class Socket {
  static all: Socket[] = [];
  onopen: (() => void) | null = null;
  onmessage: ((event: { data: ArrayBuffer }) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;
  sent: string[] = [];
  closed = false;
  constructor(public url: string) {
    Socket.all.push(this);
  }
  send(value: string) {
    this.sent.push(value);
  }
  close() {
    this.closed = true;
  }
}
let container: HTMLDivElement;
let root: ReturnType<typeof createRoot>;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('WebSocket', Socket);
  vi.stubGlobal(
    'fetch',
    vi.fn(async () => ({
      ok: true,
      json: async () => ({
        schema_version: '0.1.0',
        ok: true,
        data: { run_id: 'run-1', revision, bindings: [binding] },
        error: null,
      }),
    })),
  );
  vi.stubGlobal(
    'URL',
    Object.assign(URL, {
      createObjectURL: vi.fn(() => 'blob:front'),
      revokeObjectURL: vi.fn(),
    }),
  );
  Socket.all = [];
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});
afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});
it('sends text once during a data-admitted degraded run', async () => {
  const chatGraph = {
    ...graph,
    cores: {
      isos: {
        layers: {
          ui: {
            groups: {
              text: {
                nodes: {
                  sender: {
                    id: 'sender',
                    node_type: 'isos.ui.text.speak_text@v0.2',
                    label: 'Sender',
                    description: '',
                  },
                },
              },
            },
          },
        },
      },
      ei: {
        layers: {
          cognition: {
            groups: {
              context: {
                nodes: {
                  environment: {
                    id: 'environment',
                    node_type: 'ei.cognition.context.environment@v0.2',
                    label: 'Context',
                    description: '',
                    inputs: {
                      hear_text: {
                        node: 'isos/ui/text/sender',
                        output: 'text',
                      },
                    },
                  },
                },
              },
            },
          },
        },
      },
    },
  };
  const submitText = vi.fn(async (_url: string, init: RequestInit) => {
    const input = JSON.parse(String(init.body));
    return {
      ok: true,
      json: async () => ({
        schema_version: '0.1.0',
        ok: true,
        error: null,
        data: {
          run_id: input.run_id,
          revision: input.active_revision,
          event_id: input.event_id,
        },
      }),
    };
  });
  vi.stubGlobal('fetch', submitText);
  const admitted: ProcessStatus = {
    ...status,
    state: 'degraded',
    data_admission_open: true,
  };
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={chatGraph}
        revision={revision}
        status={admitted}
        visible
      />,
    ),
  );
  const field = container.querySelector('textarea')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')!.set!.call(
      field,
      'Inspect',
    );
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
  const send = container.querySelector<HTMLButtonElement>('.monitor-chat form button')!;
  expect(send.disabled).toBe(false);
  await act(async () => send.click());
  expect(submitText).toHaveBeenCalledTimes(1);
  const [url, init] = submitText.mock.calls[0];
  expect(url).toMatch(/\/nodes\/text$/);
  expect(JSON.parse(String(init.body))).toEqual({
    schema_version: 1,
    node: 'isos/ui/text/sender',
    text: 'Inspect',
    event_id: expect.any(String),
    run_id: 'run-1',
    active_revision: revision,
  });
  expect(container.querySelector('.monitor-chat [aria-label="You"]')?.textContent).toContain(
    'Inspect',
  );
});

it('exposes control without opening a frame subscription for an unwired input', async () => {
  const controller = 'eos/primary/hardware/camera/control';
  vi.stubGlobal(
    'fetch',
    vi.fn(async () => ({
      ok: true,
      json: async () => ({
        schema_version: '0.1.0',
        ok: true,
        error: null,
        data: {
          run_id: 'run-1',
          revision,
          bindings: [
            {
              ...binding,
              frame_connected: false,
              source_path: controller,
              transfer_path: controller,
              control: {
                control_node: binding.monitor_path,
                ingress_path: controller,
                mode: 'free_fly',
                position_limit: 1000,
                pitch_limit_deg: 89,
                default_speed: 2,
                max_speed: 10,
                max_rate_hz: 30,
                lease_ms: 3000,
              },
            },
          ],
        },
      }),
    })),
  );
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision={revision}
        status={status}
        visible
      />,
    ),
  );
  expect(Socket.all).toHaveLength(0);
  expect(container.textContent).toContain('Frame input is unwired');
  expect(container.textContent).toContain('Click to control');
});

it('subscribes by monitor and clears matching frames on Stop', async () => {
  let now = 1000;
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision={revision}
        status={status}
        visible
      />,
    ),
  );
  const socket = Socket.all[0];
  expect(socket.url).toContain('/api/isos/v1/vision/ws');
  await act(async () => socket.onopen?.());
  expect(JSON.parse(socket.sent[0])).toEqual({
    monitor_path: binding.monitor_path,
    run_id: 'run-1',
    revision,
  });
  expect(container.textContent).toContain(`Vision output${binding.transfer_path}`);
  expect(container.textContent).toContain('Transfer interval200 ms');
  const frame = {
    sample: {
      source_time_ns: 1,
      clock: 'simulation',
      sequence: 0,
      frame_id: 'front-1',
    },
    width_px: 640,
    height_px: 480,
    encoding: 'jpeg',
    data: btoa(String.fromCharCode(0xff, 0xd8, 0xff, 0xd9)),
  };
  await act(async () => socket.onmessage?.({ data: packet(frame, 0) }));
  expect(container.querySelector('img')?.getAttribute('src')).toBe('blob:front');
  expect(container.textContent).toContain('Received frame640 × 480 px');
  expect(container.textContent).toContain(binding.source_path);
  expect(container.textContent).toContain('FormatJPEG');
  expect(container.textContent).toContain('Delivered FPS0.0 Hz');
  expect(container.textContent).toContain('Frame IDfront-1');
  expect(container.textContent).toContain('Capture output sequence0');
  expect(container.textContent).toContain('Source sample sequence0');
  expect(container.textContent).toContain('Skipped capture outputs0');
  await act(async () => socket.onmessage?.({ data: packet(frame, 0) }));
  expect(container.querySelector('img')?.getAttribute('src')).toBe('blob:front');
  expect(container.textContent).toContain('Receiving frames');
  expect(URL.revokeObjectURL).not.toHaveBeenCalled();
  now = 1250;
  let present: FrameRequestCallback | undefined;
  const schedule = vi.spyOn(window, 'requestAnimationFrame').mockImplementation((callback) => {
    present = callback;
    return 1;
  });
  schedule.mockClear();
  await act(async () => {
    socket.onmessage?.({ data: packet(frame, 2) });
    socket.onmessage?.({
      data: packet({ ...frame, sample: { ...frame.sample, sequence: 100 } }, 3),
    });
  });
  expect(schedule).toHaveBeenCalledTimes(1);
  expect(URL.createObjectURL).toHaveBeenCalledTimes(1);
  await act(async () => present?.(now));
  expect(URL.createObjectURL).toHaveBeenCalledTimes(2);
  expect(container.textContent).toContain('Delivered FPS8.0 Hz');
  expect(container.textContent).toContain('Capture output sequence3');
  expect(container.textContent).toContain('Source sample sequence100');
  expect(container.textContent).toContain('Skipped capture outputs1');
  await act(async () => socket.onmessage?.({ data: packet(frame, 0) }));
  expect(container.querySelector('img')?.getAttribute('src')).toBe('blob:front');
  expect(container.textContent).toContain('Receiving frames');
  expect(container.textContent).toContain('Delivered FPS8.0 Hz');
  await act(async () => socket.onmessage?.({ data: packet(frame, 4) }));
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision={revision}
        status={{
          ...status,
          state: 'stopped',
          run_id: null,
          run_id_state: 'none',
          active_revision: null,
        }}
        visible
      />,
    ),
  );
  expect(socket.closed).toBe(true);
  await act(async () => present?.(now));
  expect(URL.createObjectURL).toHaveBeenCalledTimes(2);
  expect(container.querySelector('img')).toBeNull();
  expect(container.textContent).not.toContain('Received frame');
});

it('shows a larger received frame in Chinese and clears details on disconnect', async () => {
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="cn"
        graph={graph}
        revision={revision}
        status={status}
        visible
      />,
    ),
  );
  const socket = Socket.all[0];
  const frame = {
    sample: {
      source_time_ns: 1,
      clock: 'simulation',
      sequence: 0,
      frame_id: 'agentview-right',
    },
    width_px: 1280,
    height_px: 720,
    encoding: 'jpeg',
    data: btoa(String.fromCharCode(0xff, 0xd8, 0xff, 0xd9)),
  };
  await act(async () => socket.onmessage?.({ data: packet(frame, 0) }));
  expect(container.textContent).toContain('收到的画面1280 × 720 px');
  expect(container.textContent).toContain('相机来源');
  await act(async () => socket.onclose?.());
  expect(container.querySelector('img')).toBeNull();
  expect(container.textContent).not.toContain('收到的画面');
});

it('reconnects a closed stream for the same fenced run without reloading the page', async () => {
  vi.useFakeTimers();
  try {
    await act(async () =>
      root.render(
        <GraphVision
          {...monitorProps}
          lang="en"
          graph={graph}
          revision={revision}
          status={status}
          visible
        />,
      ),
    );
    const first = Socket.all[0];
    await act(async () => first.onclose?.());
    expect(container.textContent).toContain('Disconnected');
    await act(async () => {
      await vi.advanceTimersByTimeAsync(500);
    });
    expect(Socket.all).toHaveLength(2);
    await act(async () => Socket.all[1].onopen?.());
    expect(JSON.parse(Socket.all[1].sent[0])).toEqual({
      monitor_path: binding.monitor_path,
      run_id: 'run-1',
      revision,
    });
    await act(async () => Socket.all[1].onclose?.());
    await act(async () => {
      await vi.advanceTimersByTimeAsync(500);
    });
    expect(Socket.all).toHaveLength(2);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(500);
    });
    expect(Socket.all).toHaveLength(3);
  } finally {
    vi.useRealTimers();
  }
});

it('clears received details when hidden or the running revision becomes stale', async () => {
  const frame = {
    sample: {
      source_time_ns: 1,
      clock: 'simulation',
      sequence: 0,
      frame_id: 'front-1',
    },
    width_px: 640,
    height_px: 480,
    encoding: 'jpeg',
    data: btoa(String.fromCharCode(0xff, 0xd8, 0xff, 0xd9)),
  };
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision={revision}
        status={status}
        visible
      />,
    ),
  );
  const first = Socket.all[0];
  await act(async () => first.onmessage?.({ data: packet(frame, 0) }));
  expect(container.textContent).toContain('Received frame');
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision={revision}
        status={status}
        visible={false}
      />,
    ),
  );
  expect(first.closed).toBe(true);
  expect(container.textContent).not.toContain('Received frame');
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision={revision}
        status={status}
        visible
      />,
    ),
  );
  const second = Socket.all[1];
  await act(async () => second.onmessage?.({ data: packet(frame, 0) }));
  expect(container.textContent).toContain('Received frame');
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision={revision}
        status={{ ...status, active_revision: 'b'.repeat(64) }}
        visible
      />,
    ),
  );
  expect(second.closed).toBe(true);
  expect(container.textContent).not.toContain('Received frame');
});

it('rejects a malformed repeated frame before retaining the image', async () => {
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision={revision}
        status={status}
        visible
      />,
    ),
  );
  const socket = Socket.all[0];
  const frame = {
    sample: {
      source_time_ns: 1,
      clock: 'simulation',
      sequence: 0,
      frame_id: 'front-1',
    },
    width_px: 1,
    height_px: 1,
    encoding: 'jpeg',
    data: btoa(String.fromCharCode(0xff, 0xd8, 0xff, 0xd9)),
  };
  await act(async () => socket.onmessage?.({ data: packet(frame, 0) }));
  await act(async () => socket.onmessage?.({ data: packet({ ...frame, data: btoa('nope') }, 0) }));
  expect(container.querySelector('img')).toBeNull();
  expect(container.textContent).toContain('jpeg_invalid');
  expect(container.textContent).not.toContain('Received frame');
});

it('retains a completed single-frame subscription during a data-admitted degraded run', async () => {
  vi.stubGlobal(
    'fetch',
    vi.fn(async () => ({
      ok: true,
      json: async () => ({
        schema_version: '0.1.0',
        ok: true,
        error: null,
        data: {
          run_id: 'run-1',
          revision,
          bindings: [{ ...binding, single_frame: true }],
        },
      }),
    })),
  );
  const degraded: ProcessStatus = {
    ...status,
    state: 'degraded',
    data_admission_open: true,
  };
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision={revision}
        status={degraded}
        visible
      />,
    ),
  );
  const socket = Socket.all[0];
  const frame = {
    sample: {
      source_time_ns: 1,
      clock: 'simulation',
      sequence: 0,
      frame_id: 'front-1',
    },
    width_px: 640,
    height_px: 480,
    encoding: 'jpeg',
    data: btoa(String.fromCharCode(0xff, 0xd8, 0xff, 0xd9)),
  };
  await act(async () => socket.onmessage?.({ data: packet(frame, 0) }));
  await act(async () => socket.onclose?.());
  expect(container.querySelector('img')?.getAttribute('src')).toBe('blob:front');
  await act(async () => {
    document.dispatchEvent(new Event('visibilitychange'));
  });
  expect(Socket.all).toHaveLength(1);
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision={revision}
        status={{ ...degraded, data_admission_open: false }}
        visible
      />,
    ),
  );
  expect(container.querySelector('img')).toBeNull();
});

it('keeps logs live with no camera graph or while camera subscriptions are fenced', async () => {
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={null}
        revision=""
        status={null}
        visible={false}
      />,
    ),
  );
  expect(container.querySelector('[role="log"]')?.getAttribute('data-visible')).toBe('true');
  const close = container.querySelector<HTMLButtonElement>('button[aria-label="Close Logs"]')!;
  await act(async () => close.click());
  expect(container.querySelector('[role="log"]')).toBeNull();
  const logs = Array.from(
    container.querySelectorAll<HTMLButtonElement>('button[role="switch"]'),
  ).find(
    (button) =>
      document.getElementById(button.getAttribute('aria-labelledby') ?? '')?.textContent === 'Logs',
  )!;
  await act(async () => logs.click());
  expect(container.querySelector('[role="log"]')?.getAttribute('data-visible')).toBe('true');
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision={'b'.repeat(64)}
        status={status}
        visible
      />,
    ),
  );
  expect(container.querySelector('[role="log"]')?.getAttribute('data-visible')).toBe('true');
  expect(container.textContent).toContain('Waiting for the selected graph to run');
  expect(Socket.all).toHaveLength(0);
});

it('draws RGB8 on the canvas without a JPEG object URL', async () => {
  const rendered = { width: 2, height: 1, data: new Uint8ClampedArray(8) };
  const putImageData = vi.fn();
  const getContext = vi.spyOn(HTMLCanvasElement.prototype, 'getContext');
  getContext.mockReturnValue({
    createImageData: () => rendered,
    putImageData,
  } as unknown as CanvasRenderingContext2D);
  await act(async () => {
    root.render(
      <GraphVision
        lang="en"
        graph={graph}
        status={status}
        revision={revision}
        visible
        {...monitorProps}
      />,
    );
  });
  const ws = Socket.all[0];
  expect(ws).toBeDefined();
  await act(async () => {
    ws.onmessage?.({
      data: packet(
        {
          sample: {
            source_time_ns: 42,
            clock: 'simulation',
            sequence: 1,
            frame_id: 'rgb',
          },
          width_px: 2,
          height_px: 1,
          encoding: 'rgb8',
          data: btoa('\x01\x02\x03\x04\x05\x06'),
        },
        1,
      ),
    });
  });
  expect(putImageData).toHaveBeenCalledWith(rendered, 0, 0);
  expect([...rendered.data]).toEqual([1, 2, 3, 255, 4, 5, 6, 255]);
  expect(container.querySelector('canvas')?.hidden).toBe(false);
  expect(URL.createObjectURL).not.toHaveBeenCalled();
});

it('lists monitor windows without bindings and explains what is missing when opened', async () => {
  await act(async () =>
    root.render(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={null}
        revision=""
        status={null}
        visible={false}
      />,
    ),
  );
  const switches = Array.from(
    container.querySelectorAll<HTMLButtonElement>('button[role="switch"]'),
  );
  const modelSwitches = switches.filter((button) =>
    document
      .getElementById(button.getAttribute('aria-labelledby') ?? '')
      ?.textContent?.startsWith('Model'),
  );
  expect(modelSwitches).toHaveLength(1);
  expect(
    document.getElementById(modelSwitches[0].getAttribute('aria-labelledby')!)?.textContent,
  ).toBe('Model');
  expect(container.textContent).toContain('This graph has no Model monitor node.');
  for (const [title, message] of [
    ['Mission', 'This graph has no Mission Memory node.'],
    ['Camera', 'This graph has no camera monitor node.'],
    ['Chat', 'This graph has no bound chat input or output.'],
  ]) {
    const toggle = switches.find(
      (button) =>
        document.getElementById(button.getAttribute('aria-labelledby') ?? '')?.textContent ===
        title,
    );
    expect(toggle).toBeTruthy();
    await act(async () => toggle!.click());
    expect(container.textContent).toContain(message);
  }
});
