import { Type } from "@sinclair/typebox";

const AGENT_SERVER_URL = process.env.AGENT_SERVER_URL || "http://127.0.0.1:8090";

export default {
  id: "agent-bridge",
  name: "Agent Bridge",
  register(api: any) {
    api.registerTool({
      name: "agent_query",
      description: "Send a message to the Rust agent server and get a response",
      parameters: Type.Object({
        message: Type.String({ description: "The message to send to the agent" }),
      }),
      async execute(_id: string, params: { message: string }) {
        const resp = await fetch(`${AGENT_SERVER_URL}/agent`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ message: params.message }),
        });

        if (!resp.ok) {
          const text = await resp.text();
          return {
            content: [{ type: "text", text: `Error (${resp.status}): ${text}` }],
          };
        }

        const data = await resp.json();
        return {
          content: [{ type: "text", text: data.response }],
        };
      },
    });
  },
};
