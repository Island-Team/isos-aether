import { describe, expect, it } from 'vitest';
import {
  draftValidationStamp,
  validationDisplayIsCurrent,
  validationResponseIsCurrent,
} from '@/components/isos/graph/graph-validation';

describe('draft validation generation', () => {
  it('ignores a late response after edit, undo, or redo and accepts the newly checked draft', () => {
    const original = { nodes: ['camera'] };
    const edited = { nodes: ['camera', 'gate'] };
    const checkedOriginal = draftValidationStamp(original, 7);
    expect(validationDisplayIsCurrent(checkedOriginal, JSON.stringify(original), 7)).toBe(true);
    expect(validationResponseIsCurrent(7, 8)).toBe(false); // edit
    expect(validationDisplayIsCurrent(checkedOriginal, JSON.stringify(edited), 8)).toBe(false);
    expect(validationResponseIsCurrent(7, 9)).toBe(false); // undo
    expect(validationDisplayIsCurrent(checkedOriginal, JSON.stringify(original), 9)).toBe(false);
    expect(validationResponseIsCurrent(7, 10)).toBe(false); // redo
    expect(validationDisplayIsCurrent(checkedOriginal, JSON.stringify(edited), 10)).toBe(false);
    const checkedEdited = draftValidationStamp(edited, 10);
    expect(validationDisplayIsCurrent(checkedEdited, JSON.stringify(edited), 10)).toBe(true);
  });
});
