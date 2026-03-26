<div align="center">
  <h1>OpenClaw Agent Bridge</h1>
  <p>A Rust HTTP agent server with an OpenClaw plugin for seamless integration.</p>
</div>

---

## About

This project provides a custom agent that integrates with [OpenClaw](https://github.com/openclaw/openclaw) via the plugin tool system. The agent runs as a standalone Rust HTTP server, and a thin TypeScript plugin registers it as a tool available to all OpenClaw agents.

## Features

- Standalone Rust HTTP agent server using axum
- OpenClaw plugin that registers an `agent_query` tool
- Configurable server address via environment variable
- Simple JSON request/response contract

## Quick Start

### 1. Start the agent server

```bash
cd agent-server
cargo build
cargo run
```

The server listens on `127.0.0.1:8090` by default.

### 2. Install the OpenClaw plugin

```bash
cd openclaw-plugin
npm install
npm run build
```

Add to your OpenClaw config (`~/.openclaw/openclaw.json`):

```json
{
  "plugins": {
    "entries": {
      "agent-bridge": {
        "enabled": true,
        "path": "/absolute/path/to/openclaw-plugin"
      }
    }
  }
}
```

Restart the gateway:

```bash
openclaw gateway restart
```

### 3. Test it

```bash
curl -X POST http://127.0.0.1:8090/agent \
  -H 'Content-Type: application/json' \
  -d '{"message": "hello"}'
```

```json
{"response": "Hello, World!"}
```

## Configuration

| Variable | Default | Description |
|---|---|---|
| `AGENT_SERVER_URL` | `http://127.0.0.1:8090` | Agent server address used by the plugin |

## Project Structure

| Directory | Description |
|---|---|
| `agent-server/` | Rust HTTP server — the agent implementation |
| `openclaw-plugin/` | TypeScript OpenClaw plugin — thin bridge to the server |

## API

### `POST /agent`

Send a message to the agent.

**Request:**

```json
{"message": "your input here"}
```

**Response:**

```json
{"response": "Hello, World!"}
```

## License

MIT
