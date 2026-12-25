import { test, expect } from '@playwright/test';
import {
  generateCodeVerifier,
  generateState,
  isValidCodeChallenge,
  isValidCodeVerifier,
  isValidState,
  loopbackRedirectUri,
  s256Challenge
} from '../src/lib/auth/pkce';
import { flattenHistory } from '../src/lib/api/chatsApi';
import { buildCompletionBody } from '../src/lib/api/completionsApi';
import {
  citationFromSource,
  decodeEnvelope,
  toolNameFromItem
} from '../src/lib/api/realtimeDecode';
import type { ChatHistory } from '../src/lib/api/types';

test('PKCE S256 matches the RFC 7636 Appendix B vector', async () => {
  const verifier = 'dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk';
  const challenge = await s256Challenge(verifier);
  expect(challenge).toBe('E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM');
  expect(isValidCodeChallenge(challenge)).toBe(true);
});

test('generated verifier and state satisfy contract constraints', async () => {
  const verifier = generateCodeVerifier();
  const state = generateState();
  expect(isValidCodeVerifier(verifier)).toBe(true);
  expect(isValidState(state)).toBe(true);
  expect(isValidCodeChallenge(await s256Challenge(verifier))).toBe(true);
});

test('loopback redirect requires http://127.0.0.1:<port>', () => {
  expect(
    loopbackRedirectUri({
      protocol: 'http:',
      hostname: '127.0.0.1',
      port: '4173'
    })
  ).toBe('http://127.0.0.1:4173/callback');
  expect(
    loopbackRedirectUri({
      protocol: 'http:',
      hostname: 'localhost',
      port: '4173'
    })
  ).toBe('http://127.0.0.1:4173/callback');
  for (const location of [
    { protocol: 'https:', hostname: '127.0.0.1', port: '4173' },
    { protocol: 'http:', hostname: 'example.com', port: '80' },
    { protocol: 'http:', hostname: '127.0.0.1', port: '' }
  ]) {
    expect(() => loopbackRedirectUri(location)).toThrow();
  }
});

test('flattenHistory walks currentId to root, branch-selected, safe on cycles/orphans', () => {
  const history: ChatHistory = {
    currentId: 'm3',
    messages: {
      m1: {
        id: 'm1',
        parentId: null,
        childrenIds: ['m2'],
        role: 'user',
        content: 'hi',
        timestamp: 10
      },
      m2: {
        id: 'm2',
        parentId: 'm1',
        childrenIds: ['m3', 'alt'],
        role: 'assistant',
        content: 'hello',
        timestamp: 11,
        done: true
      },
      alt: {
        id: 'alt',
        parentId: 'm2',
        childrenIds: [],
        role: 'assistant',
        content: 'other branch',
        timestamp: 11
      },
      m3: {
        id: 'm3',
        parentId: 'm2',
        childrenIds: [],
        role: 'user',
        content: 'again',
        timestamp: 12
      },
      orphan: {
        id: 'orphan',
        parentId: 'missing',
        childrenIds: [],
        role: 'assistant',
        content: 'no current pointer reaches me',
        timestamp: 13
      }
    }
  };
  const flat = flattenHistory(history);
  expect(flat.map((message) => message.id)).toEqual(['m1', 'm2', 'm3']);
  expect(flat.map((message) => message.content)).toEqual(['hi', 'hello', 'again']);
  expect(flat[0].timestampSec).toBe(10);
  expect(
    flattenHistory({ currentId: 'ghost', messages: history.messages })
  ).toEqual([]);
  const cycle: ChatHistory = {
    currentId: 'a',
    messages: {
      a: { id: 'a', parentId: 'b', role: 'user', content: 'a' },
      b: { id: 'b', parentId: 'a', role: 'assistant', content: 'b' }
    }
  };
  expect(flattenHistory(cycle).map((message) => message.id)).toEqual([
    'b',
    'a'
  ]);
});

test('buildCompletionBody enforces the rule-3 quad and never fabricates session_id', () => {
  const messages = [{ role: 'user' as const, content: 'hi' }];
  const newChat = buildCompletionBody({
    model: 'm1',
    messages,
    assistantMessageId: 'assistant-1',
    chatId: null,
    sessionId: null
  });
  expect(newChat).toEqual({
    model: 'm1',
    messages,
    id: 'assistant-1',
    stream: true,
    parent_id: null
  });
  expect('chat_id' in newChat).toBe(false);
  expect('session_id' in newChat).toBe(false);

  const existing = buildCompletionBody({
    model: 'm1',
    messages,
    assistantMessageId: 'assistant-2',
    chatId: 'chat-1',
    sessionId: 'sid-abc'
  });
  expect(existing).toEqual({
    model: 'm1',
    messages,
    id: 'assistant-2',
    stream: true,
    chat_id: 'chat-1',
    session_id: 'sid-abc'
  });
  expect('parent_id' in existing).toBe(false);

  const noSocket = buildCompletionBody({
    model: 'm1',
    messages,
    assistantMessageId: 'assistant-3',
    chatId: 'chat-1',
    sessionId: null
  });
  expect('session_id' in noSocket).toBe(false);
});

test('decodeEnvelope decodes deltas/done/error and suppresses internal events', () => {
  expect(
    decodeEnvelope({
      chat_id: 'c',
      message_id: 'm',
      data: {
        type: 'response:completion',
        data: { type: 'response.output_text.delta', delta: 'Hi' }
      }
    })
  ).toEqual([{ type: 'delta', chatId: 'c', messageId: 'm', text: 'Hi' }]);

  expect(
    decodeEnvelope({
      chat_id: 'c',
      message_id: 'm',
      internal: true,
      data: {
        type: 'response:completion',
        data: { type: 'response.output_text.delta', delta: 'x' }
      }
    })
  ).toEqual([]);

  expect(
    decodeEnvelope({
      chat_id: 'c',
      message_id: 'm',
      data: { type: 'chat:completion', data: { done: true, title: '' } }
    })
  ).toEqual([{ type: 'done', chatId: 'c', messageId: 'm', title: null }]);

  expect(
    decodeEnvelope({
      chat_id: 'c',
      message_id: 'm',
      data: { type: 'chat:message:error', data: { error: { content: 'boom' } } }
    })
  ).toEqual([{ type: 'error', chatId: 'c', messageId: 'm', message: 'boom' }]);
});

test('tool and citation parsers mirror the Swift reference shapes', () => {
  expect(toolNameFromItem({ name: 'search' })).toBe('search');
  expect(
    toolNameFromItem({ type: 'function_call', function: { name: 'read_file' } })
  ).toBe('read_file');
  expect(toolNameFromItem({ type: 'web_search_call' })).toBe('web search');
  expect(toolNameFromItem({})).toBe('tool');
  expect(
    citationFromSource({
      source: { name: 'Architecture', url: 'https://example.invalid/a' }
    })
  ).toEqual({ title: 'Architecture', url: 'https://example.invalid/a' });
  expect(
    citationFromSource({
      source: { name: 'Doc' },
      metadata: [{ source: 'docs/architecture.md' }]
    })
  ).toEqual({ title: 'Doc', url: 'docs/architecture.md' });
  expect(citationFromSource({})).toBeNull();
});
