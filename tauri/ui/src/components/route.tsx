import * as React from "react";

export type RouteState = "idle" | "connecting" | "error" | "ok";

export interface RouteLabels {
  mode: "direct" | "ssh";
  server: string;
  host: string;
  user: string;
  sshPort: string;
  remotePort: string;
}

const NODE_W = 248;
const NODE_H = 56;
const GAP = 44;
const X = (320 - NODE_W) / 2;

function truncate(value: string, max = 30): string {
  const text = value.trim();
  if (text.length <= max) return text;
  return `${text.slice(0, max - 1)}…`;
}

function describeRoute(labels: RouteLabels): string {
  if (labels.mode === "ssh") {
    const tunnel = labels.host.trim()
      ? `${labels.user.trim() ? `${labels.user.trim()}@` : ""}${labels.host.trim()}`
      : "SSH tunnel";
    const server = labels.host.trim()
      ? `${labels.host.trim()}:${labels.remotePort.trim() || "…"}`
      : "agent2mind server";
    return `Connection route: This computer, then SSH tunnel ${tunnel}, then agent2mind server ${server}, then Dashboard.`;
  }
  const server = labels.server.trim() || "agent2mind server";
  return `Connection route: This computer, then agent2mind server ${server}, then Dashboard.`;
}

interface NodeSpec {
  title: string;
  sub: string;
}

export function RouteDiagram({
  labels,
  state,
  live,
}: {
  labels: RouteLabels;
  state: RouteState;
  live: boolean;
}) {
  const nodes = React.useMemo<NodeSpec[]>(() => {
    if (labels.mode === "ssh") {
      const host = labels.host.trim();
      const user = labels.user.trim();
      const tunnelSub = host
        ? truncate(`${user ? `${user}@` : ""}${host}:${labels.sshPort.trim() || "…"}`)
        : "host not set yet";
      const serverSub = host
        ? truncate(`${host}:${labels.remotePort.trim() || "…"}`)
        : "host not set yet";
      return [
        { title: "This computer", sub: "launcher" },
        { title: "SSH tunnel", sub: tunnelSub },
        { title: "agent2mind server", sub: serverSub },
        { title: "Dashboard", sub: "opens on connect" },
      ];
    }
    const server = labels.server.trim();
    return [
      { title: "This computer", sub: "launcher" },
      { title: "agent2mind server", sub: server ? truncate(server) : "address not set yet" },
      { title: "Dashboard", sub: "opens on connect" },
    ];
  }, [labels]);

  const height = nodes.length * NODE_H + (nodes.length - 1) * GAP + 8;

  return (
    <svg
      className="route-diagram"
      data-state={state}
      data-motion={live ? "live" : "still"}
      viewBox={`0 0 320 ${height}`}
      role="img"
      aria-label={describeRoute(labels)}
    >
      {nodes.slice(0, -1).map((_, i) => {
        const y1 = 4 + i * (NODE_H + GAP) + NODE_H;
        const y2 = y1 + GAP;
        return (
          <line
            key={i}
            className={i === 0 ? "route-edge route-edge-live" : "route-edge"}
            x1={160}
            y1={y1}
            x2={160}
            y2={y2}
          />
        );
      })}
      {nodes.map((node, i) => {
        const y = 4 + i * (NODE_H + GAP);
        return (
          <g key={`${node.title}-${i}`} className="route-node">
            <rect x={X} y={y} width={NODE_W} height={NODE_H} rx={10} />
            <text x={160} y={y + 23} textAnchor="middle" fontSize={13} fontWeight={600}>
              {node.title}
            </text>
            <text
              className="route-sub"
              x={160}
              y={y + 40}
              textAnchor="middle"
              fontSize={11}
            >
              {node.sub}
            </text>
          </g>
        );
      })}
    </svg>
  );
}
