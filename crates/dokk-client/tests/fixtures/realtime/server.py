#!/usr/bin/env python3
"""Pinned python-socketio fixture for the Lane 1.1 realtime integration test.

Versions (scripts/requirements-dev.txt + spike docs/spikes/socketio-client.md):
  python-socketio==5.16.2, python-engineio==4.15.1, aiohttp (async_mode host).

Speaks the Open WebUI v0.14.3 socket contract subset that Dokk consumes
(docs/api/domains/realtime.json):
  * CONNECT auth dict {"token": ...} — only synthetic tokens accepted.
  * events:chat {chat_id, data:{type:"join"|"leave"}} -> boolean ack.
  * user-join {auth:{token}} -> object ack {id, name}.
  * server->client stream on event name "events". The envelope is NOT
    universal: message events carry {chat_id, message_id, internal?, data},
    typing carries {chat_id, user_id, user, shared, data} (no message_id),
    and access:updated carries {data} only (vendor socket/main.py:1903-1913,
    :1085-1096, :696).

Test controls (all synthetic, zero secrets — R9):
  * joining chat "chat-script"  -> one-shot scripted delta/dup/gap/snapshot/done
                                   sequence (sequence semantics per
                                   Chat.svelte:1828-1876).
  * joining chat "chat-drop"    -> one-shot server-side disconnect (exercises
                                   reconnect + auth_with rotation + re-join).
  * joining chat "chat-2"       -> one marker delta (post-reconnect liveness).
  * joining chat "chat-variants"-> one typing envelope (no message_id) + one
                                   access:updated envelope (data only); both
                                   must surface as Unrecognized, not drop.
  * GET /__observations         -> recorded connects/joins/leaves/rotations/
                                   HTTP requests for wire-shape assertions
                                   (websocket-only, no browser markers).

Prints "LISTENING <port>" on stdout once bound (port 0 = ephemeral).
"""

import argparse
import asyncio
import json

import socketio
from aiohttp import web

ALLOWED_TOKENS = {"synthetic-token-a", "synthetic-token-b"}
BROWSER_MARKER_HEADERS = {
    "origin",
    "referer",
    "sec-fetch-site",
    "sec-fetch-mode",
    "sec-fetch-dest",
    "x-webui-client",
    "cookie",
}

sio = socketio.AsyncServer(
    async_mode="aiohttp",
    cors_allowed_origins="*",
    # Fast heartbeat so the test verifies ping/pong within seconds
    # (production cadence is 25s/20s; framing is identical).
    ping_interval=1,
    ping_timeout=1,
    logger=False,
    engineio_logger=False,
)

observations = {
    "connects": [],
    "joins": [],
    "leaves": [],
    "rotations": [],
    "http": [],
    "disconnects": 0,
}
scripted = False
dropped = False
marker_sent = False
variants_sent = False


@web.middleware
async def record_http(request, handler):
    # Record only socket.io traffic — the test asserts every recorded
    # request is a websocket upgrade (zero polling). The /__observations
    # control endpoint is test plumbing, not protocol traffic.
    if request.path.startswith("/ws/socket.io"):
        observations["http"].append(
            {
                "method": request.method,
                "path_qs": request.path_qs,
                "upgrade": request.headers.get("Upgrade", ""),
            }
        )
    return await handler(request)


app = web.Application(middlewares=[record_http])
sio.attach(app, socketio_path="ws/socket.io")


@sio.event
async def connect(sid, environ, auth=None):
    scope = (environ or {}).get("asgi.scope") or {}
    headers = {k.decode().lower(): v.decode() for k, v in scope.get("headers", [])}
    token = (auth or {}).get("token")
    observations["connects"].append(
        {
            "n": len(observations["connects"]) + 1,
            "sid": sid,
            "auth": auth,
            "query": environ.get("QUERY_STRING", ""),
            "browser_markers": sorted(
                key for key in headers if key in BROWSER_MARKER_HEADERS
            ),
        }
    )
    if token not in ALLOWED_TOKENS:
        raise ConnectionRefusedError("bad token")
    # Open WebUI's connect handler emits nothing on connect (vendor
    # socket/main.py:742-800); mirror that — socketio-next drops pre-CONNECT
    # events (spike caveat).
    return True


@sio.on("events:chat")
async def events_chat(sid, data):
    global scripted, dropped, marker_sent, variants_sent
    event_type = (data.get("data") or {}).get("type")
    chat_id = data.get("chat_id")
    if event_type == "join":
        observations["joins"].append(data)
    elif event_type == "leave":
        observations["leaves"].append(data)
    else:
        return False

    async def emit_later(envelopes, delay=0.15):
        await asyncio.sleep(delay)
        for envelope in envelopes:
            await sio.emit("events", envelope, to=sid)
            await asyncio.sleep(0.02)

    loop = asyncio.get_running_loop()
    if event_type == "join" and chat_id == "chat-script" and not scripted:
        scripted = True
        loop.create_task(emit_later(script_envelopes()))
    if event_type == "join" and chat_id == "chat-drop" and not dropped:
        dropped = True

        async def drop():
            await asyncio.sleep(0.15)
            await sio.disconnect(sid)

        loop.create_task(drop())
    if event_type == "join" and chat_id == "chat-2" and not marker_sent:
        marker_sent = True
        loop.create_task(
            emit_later(
                [
                    envelope(
                        "chat-2",
                        "m2",
                        "response:completion",
                        {
                            "type": "response.output_text.delta",
                            "item_id": "i2",
                            "output_index": 0,
                            "content_index": 0,
                            "delta": "back",
                            "sequence": 1,
                        },
                    )
                ]
            )
        )
    if event_type == "join" and chat_id == "chat-variants" and not variants_sent:
        variants_sent = True
        loop.create_task(emit_later(variant_envelopes()))
    return True  # boolean ack, exactly like vendor socket/main.py:1113


def envelope(chat_id, message_id, kind, inner, internal=False):
    """Vendor envelope: {chat_id, message_id, internal?, data:{type, data}}."""
    out = {
        "chat_id": chat_id,
        "message_id": message_id,
        "data": {"type": kind, "data": inner},
    }
    if internal:
        out["internal"] = True
    return out


def script_envelopes():
    """delta seq1, delta seq2, DUP seq2, GAP seq5, snapshot seq6, done.

    Plus one internal envelope that Dokk must suppress (rule 5).
    """
    def delta(seq, text):
        return envelope(
            "chat-script",
            "m1",
            "response:completion",
            {
                "type": "response.output_text.delta",
                "item_id": "i1",
                "output_index": 0,
                "content_index": 0,
                "delta": text,
                "sequence": seq,
            },
        )

    output = [
        {
            "type": "message",
            "id": "msg-item-1",
            "status": "completed",
            "role": "assistant",
            "content": [{"type": "output_text", "text": "HelloGAP"}],
        }
    ]
    return [
        delta(1, "He"),
        delta(2, "llo"),
        delta(2, "DUP"),  # duplicate: must be skipped
        envelope(
            "chat-script",
            "m1",
            "status",
            {"description": "internal bookkeeping"},
            internal=True,
        ),
        delta(5, "GAP"),  # gap 2 -> 5: must emit Resync then the delta
        envelope(
            "chat-script",
            "m1",
            "chat:completion",
            {"output": output, "sequence": 6},
        ),
        envelope(
            "chat-script",
            "m1",
            "chat:completion",
            {"done": True, "output": output, "title": "Fixture Title"},
        ),
    ]


def variant_envelopes():
    """Non-message envelope variants on the same 'events' event name.

    Regression for the wire-verifier finding: required chat_id/message_id
    made these fail deserialization and ingest() dropped them silently.
    Shapes copied from the vendor emit sites (all data synthetic — R9).
    """
    return [
        # typing — socket/main.py:1085-1096 (no message_id, no internal).
        {
            "chat_id": "chat-variants",
            "user_id": "user-1",
            "user": {"id": "user-1", "name": "Synthetic"},
            "shared": True,
            "data": {"type": "typing", "data": {"typing": True}},
        },
        # access:updated — socket/main.py:696 (data only, no ids).
        {"data": {"type": "access:updated"}},
    ]


@sio.on("user-join")
async def user_join(sid, data=None):
    observations["rotations"].append(data)
    token = ((data or {}).get("auth") or {}).get("token")
    if token not in ALLOWED_TOKENS:
        return None  # vendor returns None on refusal (socket/main.py:801-805)
    return {"id": "user-1", "name": "Fixture User"}


@sio.event
async def disconnect(sid, reason=None):
    observations["disconnects"] += 1


async def handle_observations(request):
    return web.json_response(json.loads(json.dumps(observations)))


app.router.add_get("/__observations", handle_observations)


async def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--port", type=int, default=0)
    args = parser.parse_args()
    runner = web.AppRunner(app, access_log=None)
    await runner.setup()
    site = web.TCPSite(runner, "127.0.0.1", args.port)
    await site.start()
    port = site._server.sockets[0].getsockname()[1]
    print(f"LISTENING {port}", flush=True)
    try:
        await asyncio.Event().wait()
    finally:
        await runner.cleanup()


if __name__ == "__main__":
    asyncio.run(main())
