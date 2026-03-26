# OpenClaw Agent Bridge Plugin

A thin OpenClaw plugin that registers an `agent_query` tool, forwarding messages to the Rust agent HTTP server.

## Prerequisites

- OpenClaw installed and running
- The Rust agent server running (see `../agent-server/`)
- Node.js 22.16+ or 24+

## Build

```bash
npm install
npm run build
```

## Install into OpenClaw

1. Build the plugin (see above).

2. Register the plugin in your OpenClaw config (`~/.openclaw/openclaw.json`):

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

3. Restart the gateway:

```bash
openclaw gateway restart
```

## Configuration

The plugin connects to `http://127.0.0.1:8090` by default. Override with the `AGENT_SERVER_URL` environment variable:

```bash
AGENT_SERVER_URL=http://192.168.1.50:8090 openclaw gateway start
```

## Usage

Once installed, the `agent_query` tool is available to all OpenClaw agents. The agent can invoke it like any other tool:

```
agent_query({ message: "What is the weather?" })
```

The tool sends the message to the Rust server's `POST /agent` endpoint and returns the response.

## Testing without OpenClaw

You can verify the Rust server independently:

```bash
# Start the Rust server
cd ../agent-server && cargo run

# In another terminal, test it
curl -X POST http://127.0.0.1:8090/agent \
  -H 'Content-Type: application/json' \
  -d '{"message": "hello"}'
```

Expected response:

```json
{"response": "Hello, World!"}
```
