import { test, expect } from '@playwright/test';
import {
  emailFieldError,
  isValidEmail,
  signInPasswordError,
  signUpNameError,
  signUpPasswordError
} from '../src/lib/auth/validation';
import { normalizeAuthResponse } from '../src/lib/auth/authApi';
import { flattenHistory } from '../src/lib/api/chatsApi';
import { buildCompletionBody } from '../src/lib/api/completionsApi';
import {
  citationFromSource,
  decodeEnvelope,
  toolNameFromItem
} from '../src/lib/api/realtimeDecode';
import type { ChatHistory } from '../src/lib/api/types';

test('email validation matches the server valid_email rules', () => {
  for (const ok of ['a@test.local', 'user@example.com', 'admin@localhost']) {
    expect(isValidEmail(ok), ok).toBe(true);
  }
  for (const bad of [
    'no-at-sign',
    'a@@b.com',
    'a@b',
    'a b@c.com',
    '@b.com',
    'a@.com',
    'a@b..com'
  ]) {
    expect(isValidEmail(bad), bad).toBe(false);
  }
  expect(emailFieldError('')).not.toBeNull();
  expect(emailFieldError('nope')).not.toBeNull();
  expect(emailFieldError(' user@example.com ')).toBeNull();
});

test('password and name validation enforce the server signup minimum', () => {
  expect(signInPasswordError('')).not.toBeNull();
  expect(signInPasswordError('pw')).toBeNull();
  expect(signUpNameError('   ')).not.toBeNull();
  expect(signUpNameError('Ada')).toBeNull();
  expect(signUpPasswordError('')).not.toBeNull();
  expect(signUpPasswordError('1234567')).not.toBeNull();
  expect(signUpPasswordError('12345678')).toBeNull();
});

test('normalizeAuthResponse maps AuthResponse to ms tokens + profile', () => {
  const base = {
    token: 'access-token-fixture',
    token_type: 'Bearer',
    refresh_token: 'refresh-token-fixture',
    expires_at: 1700000000,
    id: 'u1',
    email: 'user@example.com',
    name: 'Test User',
    role: 'admin',
    profile_image_url: null
  };
  const session = normalizeAuthResponse(base);
  expect(session.tokens).toEqual({
    accessToken: 'access-token-fixture',
    refreshToken: 'refresh-token-fixture',
    expiresAtMs: 1700000000000
  });
  expect(session.user).toEqual({
    id: 'u1',
    email: 'user@example.com',
    name: 'Test User',
    role: 'admin',
    profile_image_url: null
  });
  expect(() => normalizeAuthResponse({ ...base, token: '' })).toThrow();
  expect(() =>
    normalizeAuthResponse({ ...base, expires_at: Number.NaN })
  ).toThrow();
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
    sessionId: null,
    permissionMode: 'supervised'
  });
  expect(newChat).toEqual({
    model: 'm1',
    messages,
    id: 'assistant-1',
    stream: true,
    parent_id: null,
    permission_mode: 'supervised'
  });
  expect('chat_id' in newChat).toBe(false);
  expect('session_id' in newChat).toBe(false);

  const existing = buildCompletionBody({
    model: 'm1',
    messages,
    assistantMessageId: 'assistant-2',
    chatId: 'chat-1',
    sessionId: 'sid-abc',
    permissionMode: 'auto'
  });
  expect(existing).toEqual({
    model: 'm1',
    messages,
    id: 'assistant-2',
    stream: true,
    chat_id: 'chat-1',
    session_id: 'sid-abc',
    permission_mode: 'auto'
  });
  expect('parent_id' in existing).toBe(false);

  const noSocket = buildCompletionBody({
    model: 'm1',
    messages,
    assistantMessageId: 'assistant-3',
    chatId: 'chat-1',
    sessionId: null,
    permissionMode: 'supervised'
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

test('decodeEnvelope decodes approval notices (data-only, snake_case)', () => {
  expect(
    decodeEnvelope({
      data: {
        type: 'approval:request',
        data: {
          id: 'a1',
          session_id: 's1',
          tool_name: 'run_tests',
          subject: 'cargo test',
          status: 'pending'
        }
      }
    })
  ).toEqual([
    {
      type: 'approvalRequest',
      approval: {
        id: 'a1',
        sessionId: 's1',
        toolName: 'run_tests',
        subject: 'cargo test',
        status: 'pending'
      }
    }
  ]);

  expect(
    decodeEnvelope({
      data: { type: 'approval:decided', data: { id: 'a1', status: 'allowed' } }
    })
  ).toEqual([{ type: 'approvalDecided', id: 'a1', status: 'allowed' }]);
});

test('decodeEnvelope decodes agent:tool into a toolCall event', () => {
  expect(
    decodeEnvelope({
      chat_id: 'c',
      message_id: 'm',
      data: {
        type: 'agent:tool',
        data: {
          callId: 'call_1',
          name: 'Run the test suite',
          kind: 'execute',
          status: 'pending',
          rawInput: { command: 'cargo test' }
        }
      }
    })
  ).toEqual([
    {
      type: 'toolCall',
      chatId: 'c',
      messageId: 'm',
      call: {
        callId: 'call_1',
        name: 'Run the test suite',
        title: null,
        kind: 'execute',
        status: 'pending',
        rawInput: { command: 'cargo test' }
      }
    }
  ]);
});
