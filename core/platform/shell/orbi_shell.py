"""Small command surface for the first Orbi Full Node reference shell."""
from dataclasses import dataclass

@dataclass(frozen=True)
class ShellContext:
    node_id: str
    space_count: int = 0
    active_agents: int = 0
    battery_percent: int | None = None

class OrbiShell:
    COMMANDS={"help","horizon","spaces","agents","settings","power","about"}
    def execute(self, line: str, context: ShellContext) -> str:
        if not isinstance(line,str) or len(line)>256: return "Input rejected: command too long."
        parts=line.strip().split()
        if not parts: return ""
        command=parts[0].lower()
        if len(parts)!=1 or command not in self.COMMANDS: return "Unknown command. Type 'help'."
        if command=="help": return "Commands: horizon, spaces, agents, settings, power, about, help"
        if command=="horizon": return "Intent Horizon ready. Describe an objective to begin; no action is taken without policy authorization."
        if command=="spaces": return f"Spaces available: {context.space_count}"
        if command=="agents": return f"Active agents: {context.active_agents}"
        if command=="settings": return "Settings: privacy, permissions, appearance, accessibility, updates"
        if command=="power": return "Power: telemetry unavailable" if context.battery_percent is None else f"Battery: {context.battery_percent}%"
        return f"Orbi OS reference shell | node={context.node_id} | intelligence in motion"
