import type { ComponentType, ElementType } from 'react';

export const docs: {
  path: string;
  title: string;
  headings: string[];
  load: () => Promise<{ default: ComponentType<{ components: Record<string, ElementType> }> }>;
}[];
