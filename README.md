<div align="center">
  <h1>OC Agent</h1>
  <p>An ACP agent gateway that routes messages to backend agent services over HTTP.</p>
</div>

---

## About

OC Agent is an [ACP](https://agentclientprotocol.com) (Agent Client Protocol) agent that acts as a gateway to backend HTTP services. It integrates with [OpenClaw](https://github.com/openclaw/openclaw) as a first-class agent — users talk to it directly, and it routes their messages to the appropriate backend agent over HTTP.

## Features

- ACP agent over stdio — integrates natively with OpenClaw and ACP-compatible editors
- Routes messages to multiple backend agents over HTTP
- TOML-based agent configuration with a configurable default
- Streams responses back to the client via ACP notifications

## Quick Start

### 1. Configure backend agents

```bash
cp agents.toml.example agents.toml
```

```toml
[default]
agent = "hello"

[agents.hello]
url = "http://127.0.0.1:9001/agent"

[agents.billing]
url = "http://192.168.1.10:9002/agent"
```

### 2. Build

```bash
cargo build
```

### 3. Register with OpenClaw

Add to your OpenClaw agent configuration:

```json
{
  "agents": {
    "list": [
      {
        "id": "oc-agent",
        "runtime": {
          "type": "acp",
          "acp": {
            "agent": "oc-agent",
            "command": "/path/to/oc-agent",
            "args": ["--config", "/path/to/agents.toml"]
          }
        }
      }
    ]
  }
}
```

### 4. Test standalone

The binary communicates via ACP over stdio. Backend agents must implement a simple HTTP API:

**`POST <url>`** with `{"message": "user input"}`, returning `{"response": "agent reply"}`.

## Configuration

| Option | Default | Description |
|---|---|---|
| `--config` / `AGENT_CONFIG` | (required) | Path to `agents.toml` config file |

## Backend Agent API

Backend agents receive HTTP POST requests with:

```json
{"message": "the user's message"}
```

And must respond with:

```json
{"response": "the agent's reply"}
```

## License

MIT
