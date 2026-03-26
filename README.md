<div align="center">
  <h1>OpenClaw Agent Bridge</h1>
  <p>A gateway that routes messages from OpenClaw to backend agent services over HTTP.</p>
</div>

---

## About

This project provides an agent gateway that integrates with [OpenClaw](https://github.com/openclaw/openclaw) via the plugin tool system. The gateway receives messages through an OpenClaw plugin and routes them to backend agent services based on configuration. Business logic lives in separate backend services, keeping this layer a clean public integration point.

## Features

- HTTP gateway that routes to multiple backend agents
- TOML-based agent configuration
- Optional explicit agent selection, with a configurable default
- OpenClaw plugin that registers an `agent_query` tool
- Configurable bind address and server URL

## Quick Start

### 1. Configure backend agents

Copy the example config and edit it:

```bash
cp agent-server/agents.toml.example agents.toml
```

```toml
[default]
agent = "hello"

[agents.hello]
url = "http://127.0.0.1:9001/agent"

[agents.billing]
url = "http://192.168.1.10:9002/agent"
```

### 2. Start the gateway

```bash
cd agent-server
cargo build
cargo run -- --config /path/to/agents.toml
```

The server listens on `127.0.0.1:8090` by default.

### 3. Install the OpenClaw plugin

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

### 4. Test it

```bash
# Route to default agent
curl -X POST http://127.0.0.1:8090/agent \
  -H 'Content-Type: application/json' \
  -d '{"message": "hello"}'

# Route to a specific agent
curl -X POST http://127.0.0.1:8090/agent \
  -H 'Content-Type: application/json' \
  -d '{"message": "hello", "agent": "billing"}'
```

## Configuration

### Gateway server

| Option | Default | Description |
|---|---|---|
| `--config` / `AGENT_CONFIG` | (required) | Path to `agents.toml` config file |
| `--bind` | `127.0.0.1:8090` | Address to bind the server to |

### OpenClaw plugin

| Variable | Default | Description |
|---|---|---|
| `AGENT_SERVER_URL` | `http://127.0.0.1:8090` | Gateway server address used by the plugin |

## Project Structure

| Directory | Description |
|---|---|
| `agent-server/` | Rust HTTP gateway — routes messages to backend agents |
| `openclaw-plugin/` | TypeScript OpenClaw plugin — thin bridge to the gateway |

## API

### `POST /agent`

Send a message to a backend agent.

**Request:**

```json
{"message": "your input", "agent": "billing"}
```

The `agent` field is optional. If omitted, the configured default agent is used.

**Response:**

```json
{"response": "agent's reply"}
```

## License

MIT
