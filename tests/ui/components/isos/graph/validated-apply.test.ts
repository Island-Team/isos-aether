import { beforeEach, describe, expect, it, vi } from 'vitest';
import { applyNodeGraph, validateNodeGraph, type NodeGraph } from '@/services/isos/node-graph';
import { applyGraphPlan } from '@/components/isos/graph/graph-validation';

vi.mock('@/services/isos/node-graph', () => ({
  validateNodeGraph: vi.fn(),
  applyNodeGraph: vi.fn(),
}));
const graph: NodeGraph = { version: '0.2.2', robot: { id: 'r', name: 'r' }, cores: {} };
const saved = { name: 'demo', revision: 'new-r1' };

describe('IsOS Validate before Apply', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(validateNodeGraph).mockResolvedValue({ valid: true, diagnostics: [], edges: [] });
  });

  it('does not save a rejected graph', async () => {
    vi.mocked(validateNodeGraph).mockResolvedValue({
      valid: false,
      diagnostics: [{ path: '/inputs/frame', code: 'edge_priority', message: 'Invalid nice' }],
    });
    const save = vi.fn();
    const seen = vi.fn();
    expect((await applyGraphPlan({ draft: graph, save }, () => true, seen)).state).toBe('rejected');
    expect(seen).toHaveBeenCalledOnce();
    expect(save).not.toHaveBeenCalled();
    expect(applyNodeGraph).not.toHaveBeenCalled();
  });

  it('does not save when the draft changes during validation', async () => {
    const save = vi.fn();
    const current = vi.fn().mockReturnValueOnce(true).mockReturnValueOnce(false);
    expect((await applyGraphPlan({ draft: graph, save }, current, vi.fn())).state).toBe('stale');
    expect(save).not.toHaveBeenCalled();
    expect(applyNodeGraph).not.toHaveBeenCalled();
  });

  it('fences Apply when the draft changes during the save', async () => {
    let current = true;
    const save = vi.fn(async () => {
      current = false;
      return saved;
    });
    expect((await applyGraphPlan({ draft: graph, save }, () => current, vi.fn())).state).toBe(
      'stale',
    );
    expect(save).toHaveBeenCalledOnce();
    expect(applyNodeGraph).not.toHaveBeenCalled();
  });

  it('applies the revision returned by the save when validation reports a warning', async () => {
    const warning = {
      path: '/cores/ei/layers/bridge/groups/input/nodes/trigger/inputs/activation',
      code: 'edge_required_input',
      message: 'required input activation is not connected',
    };
    const validation = { valid: true, diagnostics: [], warnings: [warning], edges: [] };
    vi.mocked(validateNodeGraph).mockResolvedValue(validation);
    vi.mocked(applyNodeGraph).mockResolvedValue({ revision: saved.revision, graph });
    const seen = vi.fn();
    const result = await applyGraphPlan(
      { draft: graph, save: async () => saved },
      () => true,
      seen,
    );
    expect(seen).toHaveBeenCalledWith(validation);
    expect(result.state).toBe('applied');
    expect(applyNodeGraph).toHaveBeenCalledWith(saved.name, saved.revision);
  });

  it('applies an exact saved revision without validating or rewriting the draft', async () => {
    vi.mocked(applyNodeGraph).mockResolvedValue({ revision: saved.revision, graph });
    const seen = vi.fn();
    expect((await applyGraphPlan({ saved }, () => true, seen)).state).toBe('applied');
    expect(validateNodeGraph).not.toHaveBeenCalled();
    expect(seen).not.toHaveBeenCalled();
    expect(applyNodeGraph).toHaveBeenCalledWith(saved.name, saved.revision);
  });

  it('uses a passing draft Check as the write guard and still calls manager Apply', async () => {
    vi.mocked(applyNodeGraph).mockResolvedValue({ revision: saved.revision, graph });
    const save = vi.fn(async () => saved);
    const plan = { draft: graph, checked: true, save };
    expect((await applyGraphPlan(plan, () => true, vi.fn())).state).toBe('applied');
    expect(save).toHaveBeenCalledOnce();
    expect(validateNodeGraph).not.toHaveBeenCalled();
    expect(applyNodeGraph).toHaveBeenCalledWith(saved.name, saved.revision);
  });

  it('propagates a manager revision rejection', async () => {
    vi.mocked(applyNodeGraph).mockRejectedValueOnce(new Error('revision conflict'));
    await expect(
      applyGraphPlan({ draft: graph, save: async () => saved }, () => true, vi.fn()),
    ).rejects.toThrow('revision conflict');
    expect(applyNodeGraph).toHaveBeenCalledOnce();
  });
});
