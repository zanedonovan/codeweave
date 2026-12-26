import { expect, it } from 'vitest';
import Graph, { ToolHandler } from './public_mcp_adapter.mjs';

it('loads the held native transport under Vitest', () => {
    expect(typeof Graph).toBe('function');
    expect(typeof ToolHandler).toBe('function');
});
