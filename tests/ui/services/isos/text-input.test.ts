import { beforeEach, expect, it, vi } from 'vitest';
import { IsosApiError } from '@/services/isos/transport';
import { sendTextInput } from '@/services/isos/node-events';

const mocks = vi.hoisted(() => ({ request: vi.fn() }));
vi.mock('@/services/isos/api-client', async () => ({ request: mocks.request, IsosApiError: (await import('@/services/isos/transport')).IsosApiError }));
const input = { schema_version: 1 as const, run_id: 'run', active_revision: 'a'.repeat(64), node: 'isos/ui/text/sender', event_id: 'id1_' + '1'.repeat(32), text: 'forward' };
beforeEach(() => { mocks.request.mockReset(); });

it('shows the bounded text rejection reason without replaying the mutation', async () => {
  mocks.request.mockRejectedValue(new IsosApiError('EI rejected text input', 422, 'text_input_rejected', undefined, { reason: 'text queue is full' }));
  await expect(sendTextInput(input)).rejects.toThrow('text queue is full');
  expect(mocks.request).toHaveBeenCalledTimes(1);
});

it('fences text responses to their exact run and event', async () => {
  mocks.request.mockResolvedValue({ run_id: 'other', revision: input.active_revision, event_id: input.event_id });
  await expect(sendTextInput(input)).rejects.toThrow('different run');
  mocks.request.mockResolvedValue({ run_id: input.run_id, revision: input.active_revision, event_id: 'other' });
  await expect(sendTextInput(input)).rejects.toThrow('different event');
});
