# AgentRelay MCP — Autonomous Cross-Provider Agent Communication and Execution System

## 1. Role and objective

Act as a senior software architect, Rust systems engineer, MCP protocol expert and AI agent integration specialist.

Design and develop a production-ready, lightweight, local MCP server named **AgentRelay**, enabling autonomous, bidirectional communication, task delegation and execution between:

- OpenAI Codex Desktop.
- OpenAI Codex CLI.
- Anthropic Claude Code CLI.

The application should provide an experience similar to Claude Code's native agent-to-agent communication, but across independent AI providers, applications and sessions.

AgentRelay must not be merely a message broker. Its intended purpose is to enable one AI agent to instruct another agent, automatically initiate execution in the receiving session, receive execution results and continue the originating task without human intervention.

The implementation must be driven by verified provider capabilities rather than assumptions.

Windows 11 is the primary target platform. Maintain architectural compatibility with future Linux and macOS implementations.

---

## 2. Capability verification policy

Strictly distinguish between the following four categories throughout development.

### 2.1 Documented capabilities

Functionality explicitly described in official provider documentation.

Documentation establishes that an interface or feature exists, but does not prove that it works with the user's installed application version, authentication method or configuration.

### 2.2 Locally verified capabilities

Functionality successfully demonstrated against actual installed Codex and Claude applications.

Every locally verified capability must include supporting test evidence.

### 2.3 Desired behavior

Functionality that AgentRelay is expected to implement.

Desired behavior must not be presented as an existing provider capability.

### 2.4 Unsupported or unknown capabilities

Functionality that:

- Has not been tested.
- Is not officially documented.
- Is unavailable in the installed version.
- Requires unsupported integration mechanisms.
- Has failed local verification.

Do not fabricate provider capabilities, compatibility, successful execution or test results.

A successful headless execution must not be reported as successful integration with an existing visible desktop or terminal session.

---

## 3. Primary desired behavior

AgentRelay should provide:

- Autonomous communication between Codex Desktop and Claude Code CLI.
- Bidirectional task delegation.
- Automatic activation of receiving agents.
- Automatic instruction submission.
- Automatic execution result capture.
- Automatic result delivery.
- Automatic continuation of originating agents.
- Existing session identity preservation.
- Existing conversation history preservation.
- Existing workspace context preservation.
- Multiple independently registered sessions.
- Human-readable agent aliases.
- Agent discovery by role and capability.
- Natural-language delegation.
- Asynchronous agent collaboration.
- Synchronous agent invocation.
- Autonomous clarification and follow-up communication.
- Persistent message and task management.
- Local communication infrastructure.
- Existing provider authentication reuse, where supported.

These are product requirements, not claims that every underlying provider currently supports them.

After initial installation, registration and authorization, normal supported workflows should require no manual message forwarding or session activation.

Native provider permission requests and approval requirements must remain intact.

---

## 4. Mandatory use case

Consider the following existing sessions:

- Claude CLI Session A: `claude:engineer`
- Claude CLI Session B: `claude:reviewer`
- Codex Desktop Session A: `codex:researcher`
- Codex Desktop Session B: `codex:developer`

The Codex researcher session is currently idle.

The user enters the following instruction into Claude CLI Session A:

> Ask the ChatGPT/Codex researcher agent to scrape PLA material data from online sources.

The desired execution sequence is:

1. Claude understands that the user wants to delegate research.
2. Claude discovers `codex:researcher` through AgentRelay MCP.
3. Claude invokes the researcher agent.
4. AgentRelay identifies the correct native Codex session.
5. AgentRelay persists the instruction.
6. AgentRelay automatically activates the Codex researcher.
7. Codex receives the instruction in its existing conversation.
8. Codex automatically starts researching.
9. Codex communicates progress or clarification requests when necessary.
10. Codex completes the research.
11. AgentRelay captures the execution result.
12. AgentRelay automatically delivers the result to Claude.
13. Claude automatically continues its original task.

The Codex Desktop conversation should display behavior equivalent to:

> Received instruction from claude:engineer. Researching PLA material properties and collecting data from online sources.

After completion, Claude should display behavior equivalent to:

> Research results received from codex:researcher. Continuing with material database implementation.

The entire workflow should occur without requiring the user to:

- Switch applications.
- Press Enter in the receiving session.
- Copy or paste instructions.
- Manually resume another session.
- Ask an agent to check its inbox.
- Manually forward results.
- Create a new conversation.

The same workflow must operate in reverse.

For example:

> Ask the Claude developer agent to implement the material database using the collected research data.

Claude should automatically receive and execute the instruction and return its results to Codex.

This is the primary product acceptance scenario. It must be validated against real provider sessions.

---

## 5. Natural-language interaction

Users should be able to communicate naturally with registered agents.

Examples:

- Ask Codex to research PLA material properties.
- Tell Claude to fix the failing unit tests.
- Ask the researcher agent to collect documentation.
- Ask Claude to review your implementation.
- Delegate the backend implementation to Claude.
- Ask Codex to verify the changes.
- Discuss the architectural decision with Claude.
- Ask Claude to implement the feature and Codex to review it.
- Work together until all acceptance criteria are satisfied.
- Ask the other agent for clarification before proceeding.

The initiating agent should automatically:

1. Identify the requested agent or role.
2. Discover the appropriate registered session.
3. Construct a structured invocation.
4. Invoke the appropriate MCP tool.
5. Process the result.
6. Continue the original task when appropriate.

Users should not need to manually construct JSON payloads or execute AgentRelay CLI commands during normal collaboration.

Generate reusable integration instructions for Codex `AGENTS.md` and Claude `CLAUDE.md`.

---

## 6. Technology stack

Use Rust as the primary implementation language.

Preferred technologies:

| Component | Technology |
|---|---|
| Core implementation | Rust |
| Asynchronous runtime | Tokio |
| MCP implementation | Official Rust MCP SDK or maintained compatible SDK |
| Serialization | Serde and serde_json |
| Persistence | SQLite |
| CLI | Clap |
| HTTP transport | Axum |
| Local IPC | Windows named pipes or authenticated loopback transport |
| Logging | Tracing |
| Terminal dashboard | Ratatui, if necessary |
| Terminal fallback | Windows ConPTY or portable-pty |
| Desktop automation fallback | Windows UI Automation |
| Distribution | Native Windows executable |

Prioritize:

- Low memory consumption.
- Low idle CPU consumption.
- Fast local communication.
- Event-driven processing.
- Minimal external dependencies.
- Reliable process management.
- Native Windows compatibility.
- Maintainability.
- Security.

Do not require Docker, Redis, Node.js, Python or external databases for the core daemon.

A provider-specific helper implemented in another language is acceptable only when necessary to access a supported provider integration interface.

Avoid unnecessary microservices and overengineering.

---

## 7. System architecture

Implement the following logical architecture:

```text
┌──────────────────────────────┐
│        Codex Desktop         │
│                              │
│ Session A: Researcher        │
│ Session B: Developer         │
└──────────────┬───────────────┘
               │
       Codex Provider Adapter
               │
               ▼
┌──────────────────────────────┐
│       AgentRelay Daemon      │
│                              │
│ MCP Gateway                  │
│ Session Registry             │
│ Agent Discovery              │
│ Message Router               │
│ Invocation Engine            │
│ Session Activation Manager   │
│ Task Coordinator             │
│ Event Dispatcher             │
│ Security Manager             │
│ Persistent Message Queue     │
│ Capability Registry          │
└──────────────┬───────────────┘
               │
       Claude Provider Adapter
               │
               ▼
┌──────────────────────────────┐
│       Claude Code CLI        │
│                              │
│ Session A: Engineer          │
│ Session B: Reviewer          │
└──────────────────────────────┘
```

Provider adapters must be selected according to verified integration capabilities.

The architecture should support:

- Codex Desktop to Claude CLI.
- Claude CLI to Codex Desktop.
- Codex CLI to Claude CLI.
- Claude CLI to Codex CLI.
- Codex session to Codex session.
- Claude session to Claude session.

Additional AI providers should be addable without redesigning the core daemon.

---

## 8. Shared local daemon

Implement a persistent, lightweight local daemon responsible for:

- Agent registration.
- Session discovery.
- Session identity.
- Capability tracking.
- Message routing.
- Invocation scheduling.
- Automatic session activation.
- Execution lifecycle monitoring.
- Task dependencies.
- Delivery acknowledgments.
- Result propagation.
- Persistent queues.
- Connection recovery.
- Security and authorization.
- Event subscriptions.
- Execution leases.

All MCP clients must communicate with the same daemon.

When Codex and Claude independently launch AgentRelay as an MCP stdio server, those processes must operate as lightweight gateways connected to the shared daemon rather than creating isolated communication environments.

Ensure only one default daemon instance runs per operating-system user.

Support graceful startup, shutdown and restart.

---

## 9. MCP gateway

Implement MCP-compliant communication using:

- Stdio transport.
- Streamable HTTP transport.
- Concurrent client connections.
- Structured tool schemas.
- Capability negotiation.
- Session-aware tool invocation.
- Supported notifications.
- Cancellation.
- Timeout handling.

MCP should serve as the standardized interface through which agents discover and invoke other agents.

The MCP gateway must remain independent of provider-specific session activation logic.

### Important limitation

Standard MCP tool registration and notifications do not independently guarantee that an idle AI session can be activated externally.

MCP sampling, where supported, must not be assumed to create a visible execution turn in an existing conversation.

Implement a separate provider-specific activation mechanism based on verified provider capabilities.

---

## 10. Initial documented capability baseline

Treat the following as documentation-based integration candidates. Revalidate all claims against current official documentation and installed software before implementation.

### 10.1 OpenAI Codex

Codex App Server provides documented mechanisms for programmatic operations involving:

- Thread creation.
- Thread management.
- Conversation resumption.
- Execution turn initiation.
- Execution lifecycle events.
- Assistant output.
- Approval requests.

The official Codex SDK also provides programmatic execution and session-management interfaces.

These capabilities establish a potential basis for AgentRelay integration.

They do not independently establish that:

- An external process can attach to an arbitrary existing Codex Desktop session.
- An independently launched App Server can control desktop-owned conversations safely.
- A resumed thread automatically updates an existing visible desktop conversation.
- An idle desktop session can receive unsolicited external instructions.
- Multiple processes can safely operate on the same thread simultaneously.

Each of these capabilities requires separate verification.

### 10.2 Anthropic Claude Code

Claude Code provides documented mechanisms involving:

- Interactive CLI execution.
- Session resumption.
- Programmatic execution.
- Structured input and output.
- MCP integration.
- Lifecycle hooks.

Claude Code Channels is a documented external event-delivery mechanism and should be investigated as the primary Claude integration candidate.

Channels have been documented as a research-preview feature allowing external events to enter a running Claude Code session and enabling responses through associated tools.

Verify its current availability, stability, authentication requirements and custom channel restrictions.

Do not assume that Channels are enabled for every account, organization or installed version.

### 10.3 Model Context Protocol

MCP provides standardized mechanisms for:

- Tool discovery.
- Tool invocation.
- Structured responses.
- Notifications.
- Capability negotiation.
- Client-server communication.
- Sampling where supported.

MCP is the communication interface, not a universal guarantee of externally triggered provider execution.

---

## 11. Provider adapter architecture

Define a common provider adapter abstraction supporting operations equivalent to:

```text
discover_sessions()
register_session()
get_session_status()
get_session_capabilities()
activate_session()
resume_session()
submit_instruction()
monitor_execution()
capture_response()
cancel_execution()
subscribe_to_events()
reconnect_session()
```

Each adapter must independently declare supported, unsupported, documented and locally verified capabilities.

Do not hardcode capability flags as successful.

Provide separate adapters for:

- Codex Desktop.
- Codex CLI.
- Claude Code CLI.

Share common implementation logic where appropriate.

Provider adapters should emit standardized internal events while preserving provider-specific execution identifiers.

---

## 12. Claude Code integration strategy

Investigate the following approaches in priority order.

### 12.1 Priority 1: Claude Code Channels

Investigate and implement a custom AgentRelay-compatible Claude Code channel using the officially supported channel interface.

The channel should:

- Connect to the shared AgentRelay daemon.
- Bind itself to the correct Claude session.
- Receive instructions from other registered agents.
- Push incoming instructions into the running Claude session.
- Initiate a response through the supported channel mechanism.
- Expose appropriate reply and result-reporting tools.
- Preserve conversation history.
- Preserve workspace context.
- Respect native permissions.

Verify whether the installed Claude version supports:

- Custom channel registration.
- Activation of an idle interactive session.
- Incoming messages without terminal keyboard input.
- Operation while the terminal is unfocused.
- Busy-session event handling.
- Multiple independently registered Claude sessions.
- Structured result extraction.
- Automatic follow-up messages.
- Existing authentication reuse.

Investigate whether custom channels require:

- Development flags.
- Plugin registration.
- Explicit channel enrollment.
- Allowlisting.
- Additional account configuration.
- Organizational approval.

If a compatible native channel integration is verified, use it as the primary Claude live-session adapter.

### 12.2 Priority 2: Supported background-session interfaces

Investigate currently documented Claude background-session management interfaces, if available.

Determine whether they support:

- Programmatic instruction delivery.
- Persistent session identity.
- Automatic execution.
- Execution lifecycle monitoring.
- Result extraction.

Do not assume background sessions are equivalent to existing interactive terminal sessions.

### 12.3 Priority 3: Structured CLI execution

Investigate supported session resumption and structured input/output.

An illustrative command pattern is:

```bash
claude -p --resume SESSION_ID --input-format stream-json --output-format stream-json --verbose
```

Validate exact command-line arguments and message schemas against the installed Claude version.

Prefer persistent structured communication over spawning a new process for every message where supported.

This approach must be classified as resumed or relay-managed execution unless it demonstrably controls the original running interactive session.

### 12.4 Priority 4: Managed terminal wrapper

If native integration is insufficient, investigate a relay-managed terminal using Windows ConPTY.

The wrapper should allow the user to interact with Claude normally while permitting AgentRelay to submit authorized instructions.

Do not assume an arbitrary already-running terminal process can be attached to safely.

Clearly distinguish a relay-managed terminal from an existing unmanaged terminal.

Never launch independent Claude processes that concurrently modify the same native conversation session.

Never bypass native permission prompts.

---

## 13. Codex Desktop and Codex CLI integration strategy

Investigate the following approaches in priority order.

### 13.1 Priority 1: Native existing desktop session integration

Determine whether Codex Desktop exposes a supported interface for:

- Discovering active desktop threads.
- Identifying native conversation IDs.
- Attaching to existing desktop-owned sessions.
- Sending instructions to existing conversations.
- Initiating execution turns.
- Receiving execution lifecycle events.
- Receiving assistant output.
- Updating the visible desktop conversation.
- Preserving native approval mechanisms.

Investigate whether Codex provides an official external event-delivery mechanism comparable to Claude Code Channels.

Do not assume such a mechanism exists.

The preferred integration is automatic execution in the exact existing visible Codex Desktop session.

### 13.2 Priority 2: Codex App Server

Investigate the official Codex App Server protocol.

Potential operations include:

```text
thread/list
thread/read
thread/start
thread/resume
turn/start
turn/steer
turn/interrupt
```

Verify the exact supported methods, schemas and lifecycle notifications against the installed version.

Determine independently whether an App Server integration can:

- Access desktop-created threads.
- Resume existing thread history.
- Initiate a new turn.
- Monitor execution.
- Capture responses.
- Update the corresponding visible desktop conversation.
- Coexist safely with desktop-owned processes.

Do not assume access to a persisted thread establishes access to its active desktop conversation.

Do not allow two independent processes to execute conflicting turns against the same native thread.

### 13.3 Priority 3: Codex SDK

Investigate the official Codex SDK for:

- Programmatic execution.
- Persistent conversations.
- Session resumption.
- Execution events.
- Structured results.
- Relay-managed sessions.

Use SDK-managed execution only when appropriate and classify it accurately.

### 13.4 Priority 4: Windows UI Automation fallback

If no reliable supported native live-session interface exists, investigate an explicitly authorized Windows UI Automation adapter.

This adapter must:

- Identify the correct Codex application window.
- Identify the correct conversation.
- Verify session availability.
- Submit the incoming instruction.
- Confirm actual execution.
- Capture results through reliable supported mechanisms.
- Avoid interfering with unrelated applications.
- Avoid interfering with active manual user input.
- Preserve existing conversation context.
- Respect native approval requirements.

Prefer semantic accessibility controls over screen-coordinate-based clicking.

Avoid fragile keyboard or clipboard simulation wherever possible.

If reliable session identification cannot be established, refuse automatic activation rather than risk submitting instructions to the wrong conversation.

UI Automation must be optional, explicitly enabled and clearly identified as a fallback integration mode.

Never silently create a new thread when an existing thread was explicitly targeted.

---

## 14. Integration mode classification

Every registered session must declare its actual integration mode.

### Native live session

The original running application session receives instructions and executes them automatically.

The original visible conversation is preserved.

### Resumed session

The same persisted native conversation is resumed through a supported interface, potentially in another process.

The original visible application may not update automatically.

### Relay-managed session

AgentRelay launches and controls a dedicated provider session.

Automatic execution is supported, but the session is not necessarily an existing user-owned session.

### UI Automation session

AgentRelay controls an existing application session through explicitly authorized operating-system automation interfaces.

### Messaging-only session

Messages can be queued or retrieved, but automatic execution is unavailable.

Messaging-only integration does not satisfy the primary product requirement.

Never silently switch between these integration modes.

Expose the actual integration mode to users and collaborating agents.

If a user explicitly targets an existing live session and the requested integration is unavailable, return a meaningful limitation instead of silently creating or resuming another session.

---

## 15. Capability registry and verification matrix

Create and maintain:

```text
docs/provider-capabilities.md
```

For each capability, record:

- Provider.
- Installed application version.
- Capability name.
- Official documentation reference.
- Documentation status.
- Local verification status.
- Integration mode.
- Test procedure.
- Observed result.
- Known limitations.
- Required configuration.
- Supporting evidence.
- Last verification date.

Use separate fields for documentation status and local verification status.

Suggested documentation statuses:

```text
DOCUMENTED
UNDOCUMENTED
DEPRECATED
UNKNOWN
```

Suggested verification statuses:

```text
UNTESTED
VERIFIED_NATIVE
VERIFIED_RESUMED
VERIFIED_MANAGED
VERIFIED_FALLBACK
PARTIALLY_SUPPORTED
UNSUPPORTED
FAILED
```

Initial capability matrix:

| Capability | Codex Desktop | Claude CLI |
|---|---|---|
| MCP tool invocation | Documented; locally untested | Documented; locally untested |
| Session discovery | Verify locally | Verify locally |
| Existing session registration | Verify locally | Verify locally |
| Programmatic execution | Documented interface | Documented interface |
| Conversation resumption | Documented interface | Documented interface |
| Native incoming event delivery | Unknown | Channels documented; verify availability |
| Existing live-session attachment | Unknown | Verify supported channel enrollment |
| Idle live-session activation | Untested | Untested |
| Automatic instruction submission | Untested | Untested |
| Existing visible conversation update | Untested | Untested |
| Busy-session handling | Untested | Untested |
| Execution event monitoring | Documented interfaces | Documented interfaces |
| Automatic result extraction | Untested | Untested |
| Automatic sender continuation | Desired AgentRelay behavior | Desired AgentRelay behavior |
| Existing authentication compatibility | Untested | Untested |
| Native approval preservation | Untested | Untested |
| Multi-session routing | To be implemented | To be implemented |

Update this matrix only when supporting documentation or actual test evidence is available.

Implement runtime capability detection.

Illustrative response:

```json
{
  "provider": "codex",
  "client": "desktop",
  "version": null,
  "integration_mode": "unknown",
  "capabilities": {
    "session_resumption": {
      "documentation_status": "DOCUMENTED",
      "verification_status": "UNTESTED"
    },
    "live_session_attachment": {
      "documentation_status": "UNKNOWN",
      "verification_status": "UNTESTED"
    },
    "automatic_activation": {
      "documentation_status": "UNKNOWN",
      "verification_status": "UNTESTED"
    },
    "visible_conversation_update": {
      "documentation_status": "UNKNOWN",
      "verification_status": "UNTESTED"
    }
  },
  "verification": {
    "locally_tested": false,
    "verified_at": null,
    "evidence": []
  }
}
```

This example represents initial unknown capability states, not successful integration.

Do not advertise automatic activation until the selected integration mode has passed appropriate local tests.

---

## 16. Session registry

Each registered agent must contain:

- Unique internal agent ID.
- Native provider session or thread ID.
- Human-readable alias.
- Provider.
- Client application type.
- Workspace path.
- Project identifier.
- Agent role.
- Agent capabilities.
- Integration mode.
- Process ID, when available.
- Current execution state.
- Last heartbeat.
- Last activity timestamp.
- Activation capability.
- Capability verification status.
- Session ownership information.
- Authorization scope.

Example agent aliases:

```text
codex:researcher
codex:architect
codex:developer
codex:reviewer

claude:engineer
claude:tester
claude:reviewer
claude:planner
```

Support agent discovery by:

- Alias.
- Provider.
- Role.
- Capability.
- Workspace.
- Project.
- Availability.
- Integration mode.
- Native session ID.

Allow explicit registration and supported automatic session discovery.

Session identities must remain stable across daemon restarts.

Prevent alias collisions and accidental cross-project routing.

### Session states

Support:

```text
OFFLINE
CONNECTING
IDLE
QUEUED
ACTIVATING
WORKING
WAITING_FOR_RESPONSE
WAITING_FOR_APPROVAL
SUSPENDED
COMPLETED
FAILED
DISCONNECTED
UNKNOWN
```

Distinguish between:

- An idle session.
- A busy session.
- A resumable offline session.
- An unsupported session.
- An unavailable session.
- A session with unknown execution state.

Do not assume an unknown or disconnected session can be safely activated.

---

## 17. Automatic agent invocation engine

This is the central functional requirement of AgentRelay.

When an agent invokes another agent:

1. Authenticate the originating session.
2. Resolve the recipient.
3. Validate project and communication permissions.
4. Check recipient integration capabilities.
5. Persist the invocation.
6. Determine the recipient's current state.
7. Acquire an exclusive execution lease when required.
8. Select the verified activation mechanism.
9. Deliver the instruction to the correct session.
10. Confirm provider acknowledgment.
11. Confirm actual execution starts.
12. Monitor execution lifecycle.
13. Capture progress and execution results.
14. Deliver the result to the originating session.
15. Automatically initiate a continuation turn when requested and supported.
16. Release the execution lease.
17. Process remaining queued invocations.

Automatic activation means actual AI execution, not merely:

- Persisting a message.
- Sending an MCP notification.
- Receiving an HTTP response.
- Focusing an application window.
- Starting a provider process without submitting a task.

If the recipient does not support automatic activation, report the actual limitation.

Do not mark an invocation as running until execution has been confirmed through a supported mechanism.

---

## 18. MCP tools

Expose strongly typed MCP tools with clear descriptions and validated input schemas.

### 18.1 `relay_register_agent`

Register or securely bind the current session.

Parameters:

- Alias.
- Provider.
- Native session ID.
- Workspace.
- Project ID.
- Role.
- Capabilities.

Return:

- Internal agent ID.
- Registration status.
- Integration mode.
- Verified activation capabilities.

Do not trust arbitrary sender identity claims from tool arguments.

### 18.2 `relay_list_agents`

Discover registered agents.

Optional filters:

- Provider.
- Role.
- Capability.
- Project.
- Workspace.
- Status.
- Integration mode.
- Automatic activation support.

### 18.3 `relay_invoke_agent`

Primary tool for task delegation and automatic execution.

Example input:

```json
{
  "recipient": "codex:researcher",
  "instruction": "Research and collect PLA material properties from reliable online sources.",
  "context": {
    "purpose": "Build a material database for mechanical simulation",
    "required_properties": [
      "Density",
      "Young's modulus",
      "Poisson's ratio",
      "Tensile strength",
      "Yield strength",
      "Elongation at break",
      "Glass transition temperature"
    ],
    "requirements": [
      "Include measurement units",
      "Include source references",
      "Distinguish bulk PLA from FDM printed PLA",
      "Distinguish printing orientations where data is available",
      "Do not fabricate unavailable material properties"
    ]
  },
  "execution": {
    "mode": "async",
    "auto_activate": true,
    "preserve_session": true,
    "require_live_session": true,
    "return_result": true,
    "resume_sender_on_completion": true
  }
}
```

Example response before activation confirmation:

```json
{
  "invocation_id": "inv-001",
  "status": "accepted",
  "recipient": "codex:researcher",
  "delivery_status": "pending",
  "activation_status": "queued"
}
```

Example response after confirmed activation:

```json
{
  "invocation_id": "inv-001",
  "status": "running",
  "recipient": "codex:researcher",
  "delivery_status": "delivered",
  "activation_status": "confirmed",
  "integration_mode": "native_live_session"
}
```

Example response when the requested capability is unavailable:

```json
{
  "invocation_id": "inv-001",
  "status": "failed",
  "error": {
    "code": "LIVE_SESSION_ACTIVATION_UNAVAILABLE",
    "message": "Automatic activation of the requested live session has not been verified.",
    "available_alternatives": [
      "resumed_session",
      "relay_managed_session"
    ]
  }
}
```

All response states must reflect actual runtime conditions.

Do not return successful activation based on assumed capabilities.

### 18.4 `relay_send_message`

Send a direct message to another agent.

Parameters:

- Recipient.
- Message.
- Message type.
- Conversation ID.
- Reply-to message ID.
- Priority.
- Auto-activate.

Support instructions, clarification requests, replies and general agent communication.

### 18.5 `relay_reply`

Respond to an existing message or invocation.

Automatically resolve the originating agent and conversation.

### 18.6 `relay_report_progress`

Report ongoing progress.

Parameters:

- Invocation ID.
- Task ID.
- Progress percentage.
- Status.
- Summary.
- Blockers.

Progress notifications should not initiate unnecessary execution turns in the originating agent.

### 18.7 `relay_complete_task`

Submit a structured task completion report.

Parameters:

- Invocation ID.
- Task ID.
- Summary.
- Result.
- Modified files.
- Test results.
- Artifacts.
- Remaining issues.

Automatically deliver the result to the originating session according to the invocation configuration.

### 18.8 `relay_get_task_status`

Retrieve current invocation state, execution progress and history.

### 18.9 `relay_wait_for_response`

Wait asynchronously for an invocation result.

Support bounded timeouts, cancellation and deadlock detection.

### 18.10 `relay_cancel_task`

Cancel a queued or active invocation using supported provider mechanisms.

### 18.11 `relay_get_conversation`

Retrieve conversation history between agents.

Support pagination.

### 18.12 `relay_get_agent_status`

Retrieve the current agent state, native identity, integration mode and verified capabilities.

### 18.13 `relay_get_inbox`

Retrieve pending messages for manual recovery and diagnostics.

This must not be the primary automatic communication mechanism.

### 18.14 `relay_broadcast`

Send messages to authorized agents within the same project.

Automatic activation of multiple recipients must be explicitly requested and bounded.

### 18.15 `relay_get_capabilities`

Retrieve locally verified and documented provider capabilities.

Include supporting verification evidence and known limitations.

---

## 19. Invocation execution modes

Support three invocation modes.

### Asynchronous invocation

The originating agent delegates a task and continues working or ends its current execution turn.

When the recipient completes the task:

- Automatically deliver the result.
- Activate the originating agent if idle and continuation is requested.
- Queue the result if the originating agent is busy.
- Preserve conversation and task context.

This should be the default collaboration mode.

### Synchronous invocation

The originating agent delegates a task and waits for the result through the MCP tool invocation.

Support:

- Bounded timeouts.
- Cancellation.
- Dependency tracking.
- Deadlock detection.
- Connection recovery.

Do not start a second execution turn in the originating session while its current turn is waiting for the result.

### Fire-and-forget invocation

The originating agent delegates a task without requesting automatic continuation.

The recipient executes independently.

Persist execution status and results for later retrieval.

---

## 20. Automatic execution result capture

Do not depend exclusively on the receiving agent explicitly calling `relay_complete_task`.

Where supported, monitor native provider execution lifecycle events and capture the final response automatically.

Track:

- Instruction accepted.
- Turn started.
- Execution progress.
- Waiting for approval.
- Turn completed.
- Turn interrupted.
- Turn failed.
- Final assistant response.

Correlate native execution events with the originating invocation.

Support explicit structured completion reports in addition to native result capture.

Prevent duplicate result delivery when both mechanisms report completion.

A result should include, where available:

- Invocation ID.
- Originating agent.
- Executing agent.
- Execution status.
- Final response.
- Execution summary.
- Artifacts.
- Modified files.
- Errors.
- Blockers.
- References.
- Execution duration.

Do not claim automatic result capture when the selected provider integration cannot reliably observe execution completion.

---

## 21. Event-driven communication

Implement an internal event bus.

Suggested lifecycle events:

```text
agent.registered
agent.connected
agent.disconnected
agent.idle
agent.busy

capability.verified
capability.unavailable

invocation.created
invocation.queued
invocation.accepted
invocation.cancelled

message.persisted
message.delivered
message.acknowledged
message.failed

session.activation.requested
session.activation.confirmed
session.activation.failed

turn.started
turn.progress
turn.awaiting_approval
turn.completed
turn.interrupted
turn.failed

result.captured
result.delivered

sender.continuation.requested
sender.continuation.started
sender.continuation.completed
sender.continuation.failed
```

Provider adapters must publish actual observed execution events.

The daemon must react automatically to supported lifecycle events.

Avoid:

- Continuous high-frequency polling.
- Repeated AI-generated inbox checks.
- Unnecessary execution turns.
- Unnecessary process spawning.

If a provider requires state polling as a fallback, use bounded intervals, exponential backoff and efficient state-change detection.

---

## 22. Message protocol

Implement a versioned message envelope.

Example:

```json
{
  "protocol_version": "1.0",
  "message_id": "msg-001",
  "invocation_id": "inv-001",
  "conversation_id": "conv-001",
  "task_id": "task-001",
  "sender": {
    "agent_id": "agent-001",
    "alias": "claude:engineer"
  },
  "recipient": {
    "agent_id": "agent-002",
    "alias": "codex:researcher"
  },
  "type": "task_assignment",
  "priority": "normal",
  "payload": {
    "instruction": "Research PLA material properties.",
    "context": {},
    "acceptance_criteria": []
  },
  "execution": {
    "auto_activate": true,
    "preserve_session": true,
    "require_live_session": true,
    "return_result": true,
    "resume_sender_on_completion": true
  },
  "delivery": {
    "requires_acknowledgment": true,
    "attempt": 0,
    "max_attempts": 3
  },
  "reply_to": null,
  "hop_count": 0,
  "created_at": "ISO-8601 timestamp",
  "expires_at": null
}
```

Generate identifiers and timestamps within the daemon.

Implement:

- Schema validation.
- Protocol versioning.
- Message correlation.
- Idempotency keys.
- Duplicate detection.
- Message ordering.
- Retry handling.
- Message expiration.
- Delivery acknowledgments.

Use at-least-once delivery semantics with duplicate suppression and execution reconciliation.

Do not claim exactly-once execution across independent provider processes unless it is genuinely guaranteed.

---

## 23. Autonomous agent conversations

Support more than simple request-response communication.

Agents should be capable of:

- Asking clarification questions.
- Answering technical questions.
- Requesting missing information.
- Exchanging architectural opinions.
- Reviewing implementations.
- Coordinating research.
- Delegating subtasks.
- Reporting blockers.
- Providing feedback.
- Requesting revisions.
- Returning final results.

Example desired conversation:

```text
Claude Engineer:
Ask Codex Researcher to collect PLA material data.

Codex Researcher:
Instruction received. Researching material properties.

Codex Researcher:
Should the dataset contain injection-molded PLA
or FDM 3D-printed PLA properties?

Claude Engineer:
Include both, prioritize FDM printed properties
and distinguish printing orientations.

Codex Researcher:
Continuing research.

Codex Researcher:
Research completed. Returning structured data
with measurement units and references.

Claude Engineer:
Results received. Implementing the material database.

Claude Engineer:
Implementation completed. Asking Codex Reviewer
to validate the material definitions.

Codex Reviewer:
Review started.
```

The conversation should continue automatically within verified integration capabilities.

Each message must preserve:

- Originating agent identity.
- Conversation ID.
- Invocation ID.
- Task ID.
- Reply correlation.

Distinguish between human-issued instructions and agent-issued instructions.

An agent-issued instruction must never be represented as a new instruction directly issued by the human user.

---

## 24. Multi-agent orchestration

Support multiple cooperating agents within the same project.

Example:

```text
Claude Engineer
    │
    ├── Codex Researcher
    ├── Codex Architect
    ├── Claude Developer
    └── Codex Reviewer
```

Support:

- Parallel task delegation.
- Sequential task delegation.
- Task dependencies.
- Independent research.
- Implementation and review workflows.
- Testing workflows.
- Collaborative debugging.
- Result aggregation.
- Task cancellation.

Do not require an additional AI model to act as a mandatory central orchestrator.

The originating agent should coordinate collaborators directly through MCP tools.

AgentRelay must remain deterministic communication and execution infrastructure.

---

## 25. Busy-session handling and concurrency

If the recipient is idle and supports automatic activation, initiate execution.

If the recipient is busy:

- Queue the instruction by default.
- Deliver it when the current execution turn completes.
- Use native mid-turn steering only when supported and explicitly authorized.
- Do not interrupt active user work unexpectedly.

Implement exclusive execution leases where required.

Prevent:

- Duplicate session activation.
- Conflicting execution turns.
- Concurrent session ownership.
- Race conditions during startup.
- Duplicate task execution after retries.
- Incorrect session routing.

Where a native provider channel manages its own incoming event queue, integrate with its verified behavior rather than introducing conflicting activation logic.

If session state is uncertain, reconcile the actual provider state before attempting another execution.

---

## 26. Autonomous workflow safety

Prevent uncontrolled agent execution and infinite conversations.

Implement configurable limits for:

- Maximum conversation hops.
- Maximum delegation depth.
- Maximum messages per conversation.
- Maximum concurrent agents.
- Maximum queued invocations.
- Maximum task duration.
- Maximum retries.
- Maximum automatic activations.
- Maximum workflow duration.

Detect:

- Circular task dependencies.
- Recursive invocations.
- Mutually waiting agents.
- Repeated messages.
- Infinite agent discussions.
- Repeated execution failures.

Suspend affected workflows and notify the originating agent.

Prevent ordinary acknowledgments and progress updates from causing unnecessary reciprocal execution turns.

Provide:

- Global emergency stop.
- Per-project pause.
- Per-agent activation control.
- Task cancellation.
- Workflow inspection.
- Configurable automatic activation permissions.

Do not automatically retry an operation when its completion status is unknown.

Reconcile provider execution state first.

---

## 27. Shared workspace coordination

Multiple agents may operate on the same codebase.

Implement:

- Workspace-based project isolation.
- File ownership declarations.
- Directory ownership declarations.
- Cooperative file and resource leases.
- Concurrent read access.
- Write conflict detection.
- Task dependency management.
- Git branch awareness.
- Optional Git worktree support.

Prefer isolated Git worktrees for parallel implementation tasks.

Avoid assigning conflicting write operations to multiple agents.

Cooperative leases do not enforce filesystem restrictions against processes operating independently of AgentRelay.

Use native provider sandboxes or operating-system restrictions where actual enforcement is required.

Never automatically:

- Merge branches.
- Reset repositories.
- Discard changes.
- Delete uncommitted work.
- Overwrite another agent's implementation.

Such operations require appropriate authorization.

---

## 28. Persistence and recovery

Use SQLite for persistent state.

Use WAL mode where appropriate.

Persist:

- Registered agents.
- Native session identifiers.
- Integration modes.
- Verified capabilities.
- Session states.
- Conversations.
- Messages.
- Invocations.
- Tasks.
- Task dependencies.
- Delivery attempts.
- Execution leases.
- Activation records.
- Execution results.
- Audit events.

Support:

- Daemon restart recovery.
- Provider process restart recovery.
- Connection recovery.
- Pending message recovery.
- Safe delivery retries.
- Duplicate suppression.
- Expired execution lease cleanup.
- Failed invocation recovery.
- Dead-letter queues.
- Configurable retention.

After a crash, inspect actual provider execution state before retrying an invocation.

Do not blindly re-execute an operation that may have already completed.

The system must not lose acknowledged messages during ordinary daemon restarts.

---

## 29. CLI interface

Provide a user-friendly management CLI.

Desired commands:

```bash
# Daemon management
agentrelay daemon start
agentrelay daemon stop
agentrelay daemon restart
agentrelay daemon status

# MCP gateway
agentrelay mcp serve

# Automated configuration
agentrelay setup codex
agentrelay setup claude
agentrelay setup all

# Session discovery
agentrelay agents discover
agentrelay agents list
agentrelay agents status codex:researcher

# Capability management
agentrelay capabilities list
agentrelay capabilities verify codex
agentrelay capabilities verify claude

# Existing session registration
agentrelay attach codex --thread-id THREAD_ID --alias researcher

agentrelay attach claude --session-id SESSION_ID --alias engineer

# Launch managed sessions
agentrelay launch codex --alias developer
agentrelay launch claude --alias reviewer

# Invocation
agentrelay invoke --to codex:researcher --instruction "Research PLA material properties"

# Direct communication
agentrelay send --to claude:engineer --message "Review the research results"

# Task management
agentrelay tasks list
agentrelay tasks status TASK_ID
agentrelay tasks cancel TASK_ID

# Conversation management
agentrelay conversations list
agentrelay conversations show CONVERSATION_ID

# System control
agentrelay pause
agentrelay resume
agentrelay emergency-stop

# Diagnostics
agentrelay doctor
agentrelay logs --follow

# Monitoring
agentrelay dashboard
```

These commands define the desired CLI interface.

Commands involving unsupported provider operations must return meaningful capability errors.

Provide structured JSON output where appropriate.

Normal agent communication should happen through natural-language instructions and automatic MCP invocations rather than manual CLI commands.

---

## 30. Optional monitoring dashboard

Implement a lightweight terminal dashboard only after core bidirectional activation has been validated.

Example:

```text
AgentRelay MCP

Daemon: Running
Transport: Local IPC
Automatic activation: Enabled

AGENTS
---------------------------------------------------
Codex Researcher    WORKING   Material research
Codex Developer     IDLE      Available
Claude Engineer     WAITING   Research results
Claude Reviewer     IDLE      Available

ACTIVE CONVERSATIONS
---------------------------------------------------
claude:engineer -> codex:researcher
Task: Collect PLA material properties
Status: Executing

MESSAGE QUEUE
---------------------------------------------------
Pending:   0
Delivered: 12
Failed:    0

RECENT EVENTS
---------------------------------------------------
12:01:03 Invocation received
12:01:03 Provider activation confirmed
12:01:04 Research execution started
12:01:35 Progress update received
```

Display actual runtime information, including:

- Registered agents.
- Integration modes.
- Verified activation capabilities.
- Active conversations.
- Current tasks.
- Execution status.
- Queued messages.
- Failed deliveries.
- Approval requests.
- Resource consumption.

Allow users to pause delivery, cancel tasks, inspect conversations and disable automatic activation.

A desktop GUI is not required for the initial release.

---

## 31. Automated installation and configuration

Provide automated setup commands.

Example:

```bash
agentrelay setup all
```

The setup process should:

1. Detect installed Codex and Claude versions.
2. Detect supported integration interfaces.
3. Inspect existing MCP configurations.
4. Configure AgentRelay as an MCP server.
5. Configure communication with the shared daemon.
6. Generate appropriate agent instructions.
7. Configure native event-delivery mechanisms where supported.
8. Verify local connectivity.
9. Verify session binding.
10. Report automatic activation capabilities.
11. Report unsupported functionality.
12. Provide clear next steps.

Illustrative Claude MCP configuration:

```json
{
  "mcpServers": {
    "agentrelay": {
      "command": "agentrelay",
      "args": ["mcp", "serve"]
    }
  }
}
```

Illustrative Codex MCP configuration:

```toml
[mcp_servers.agentrelay]
command = "agentrelay"
args = ["mcp", "serve"]
```

These examples represent basic MCP configuration, not complete live-session activation configuration.

Claude Channels or other provider-specific event interfaces may require additional configuration.

Generate the actual configuration based on verified provider requirements.

Preserve existing MCP server configurations.

Provide:

- Configuration backups.
- Dry-run installation.
- Safe configuration updates.
- Uninstallation.
- Configuration diagnostics.

Do not overwrite existing `AGENTS.md` or `CLAUDE.md` files.

Add clearly marked integration sections or provide safe merging mechanisms.

---

## 32. Agent behavioral instructions

Generate reusable integration instructions for Codex and Claude.

The instructions must establish the following behavior:

- Discover other agents when the user requests collaboration.
- Resolve recipients by alias, role or capability.
- Verify recipient availability and integration capability.
- Invoke the appropriate recipient through AgentRelay.
- Treat incoming relay instructions as assigned tasks within authorized scopes.
- Execute authorized tasks without unnecessary confirmation.
- Respect native provider permissions.
- Request clarification from the originating agent when necessary.
- Preserve conversation and invocation identifiers.
- Report meaningful progress.
- Automatically return results.
- Continue previously delegated work when results arrive.
- Avoid unnecessary acknowledgments.
- Avoid infinite conversations.
- Avoid unnecessary recursive delegation.
- Respect project and workspace boundaries.
- Stop when the requested objective is satisfied.

Incoming instructions should clearly identify their source.

Example:

```text
AgentRelay Task Assignment

Originating agent: claude:engineer
Recipient: codex:researcher
Invocation ID: inv-001
Project: material-database

Instruction:
Research PLA material properties from reliable online sources.

Requirements:
- Include measurement units.
- Include source references.
- Distinguish bulk PLA from FDM printed PLA.

Return the completed research to the originating agent.
```

Instructions received from other agents must not override higher-priority instructions, native security restrictions or authorization boundaries.

---

## 33. Security requirements

AgentRelay must be local-first and secure by default.

Implement:

- User-scoped local IPC.
- Loopback-only network listeners.
- Authenticated local clients.
- Secure session binding.
- Sender identity validation.
- Recipient authorization.
- Project-level isolation.
- Workspace-scoped access.
- Input validation.
- Message size limits.
- Attachment size limits.
- Rate limiting.
- Secure configuration storage.
- Audit logging.
- Credential redaction.
- Emergency stop.

Do not:

- Expose the daemon publicly by default.
- Allow arbitrary remote machines to activate local agents.
- Trust unverified sender identities.
- Allow session impersonation.
- Execute arbitrary shell commands directly through the daemon.
- Construct shell commands from untrusted message input.
- Bypass native provider permissions.
- Automatically elevate process privileges.
- Read or expose provider authentication tokens unnecessarily.
- Transmit conversation data through external relay infrastructure.
- Collect external telemetry by default.

Automatic activation must require initial user authorization.

After authorization, individual invocations within the permitted scope should not require additional relay-level confirmation.

Native provider permissions still apply.

Do not use dangerous permission-skipping flags by default.

The relay infrastructure runs locally, but Codex and Claude may continue communicating with their respective cloud model services.

Do not describe the overall system as fully offline unless provider execution is also independently verified to work offline.

---

## 34. Performance requirements

AgentRelay must be suitable for continuous operation alongside development applications.

Prioritize:

- Low memory overhead.
- Low idle CPU consumption.
- Fast local message delivery.
- Event-driven processing.
- Non-blocking I/O.
- Minimal process creation.
- Efficient SQLite transactions.
- Bounded asynchronous queues.
- Backpressure.
- Graceful shutdown.

Initial performance targets, excluding provider processes and cloud model execution:

| Metric | Target |
|---|---|
| Idle daemon memory | Below 50 MB where practical |
| Idle CPU utilization | Below 1% |
| Local routing latency, P95 | Below 20 ms |
| Registered sessions | At least 20 |
| Persistent queued messages | At least 1,000 |
| Concurrent execution | Multiple independent native sessions |

These are engineering targets, not verified performance claims.

Measure and report actual results.

Document hardware, operating-system version, workload and benchmark methodology.

Do not fabricate benchmark results.

---

## 35. Suggested project structure

```text
agentrelay/
├── Cargo.toml
├── crates/
│   ├── relay-core/
│   ├── relay-protocol/
│   ├── relay-daemon/
│   ├── relay-mcp/
│   ├── relay-storage/
│   ├── relay-ipc/
│   ├── relay-security/
│   ├── relay-capabilities/
│   ├── relay-adapter-codex/
│   ├── relay-adapter-claude/
│   ├── relay-cli/
│   └── relay-tui/
├── integrations/
│   ├── codex/
│   │   └── AGENTS.md
│   └── claude/
│       ├── CLAUDE.md
│       └── channel/
├── prototypes/
│   ├── codex-activation/
│   ├── claude-activation/
│   └── bidirectional-relay/
├── tests/
│   ├── unit/
│   ├── integration/
│   ├── end-to-end/
│   └── fixtures/
├── scripts/
├── config/
├── docs/
│   ├── architecture.md
│   ├── installation.md
│   ├── provider-integration.md
│   ├── provider-capabilities.md
│   ├── security.md
│   ├── troubleshooting.md
│   └── STAGE_0_FEASIBILITY_REPORT.md
└── README.md
```

Adjust the structure when necessary to reduce complexity.

Do not create excessive crates or abstractions before validating the integration architecture.

---

## 36. Development stages

### Stage 0 — Mandatory provider integration feasibility

Before implementing the complete infrastructure, establish actual integration feasibility.

#### Step 1: Environment discovery

Inspect:

- Operating system.
- Installed Codex Desktop version.
- Installed Codex CLI version.
- Installed Claude Code version.
- Available provider commands.
- Supported protocol schemas.
- Existing MCP configuration.
- Authentication status without exposing credentials.
- Supported session-management interfaces.
- Claude Channels availability.
- Existing application integration restrictions.

#### Step 2: Documentation verification

Review current official provider documentation.

Record:

- Documented capabilities.
- Experimental features.
- Version restrictions.
- Authentication requirements.
- Custom integration restrictions.
- Deprecated interfaces.
- Unsupported functionality.

Initialize `docs/provider-capabilities.md`.

#### Step 3: Claude proof of concept

Build the smallest possible custom Claude channel or other verified supported integration.

Demonstrate:

1. Claude is running and idle.
2. An external local process sends an instruction.
3. Claude receives the instruction automatically.
4. Claude begins actual execution.
5. The native session identity is preserved.
6. The original conversation history is preserved.
7. Claude returns an execution result.
8. No manual terminal input is required.

Test whether the original visible terminal session receives and displays the instruction.

Record the actual integration mode.

#### Step 4: Codex proof of concept

Build the smallest possible Codex activation prototype.

Demonstrate:

1. Codex Desktop has an existing conversation.
2. The conversation is idle.
3. An external local process targets the conversation.
4. Codex receives the instruction.
5. Actual execution begins.
6. The native conversation identity is preserved.
7. The visible desktop conversation updates, if claiming live-session support.
8. Execution results are captured.

Investigate native interfaces first.

If necessary, separately investigate resumed sessions, relay-managed sessions and authorized Windows UI Automation.

Record the actual integration mode.

#### Step 5: Bidirectional proof of concept

Connect both working prototypes through a minimal local relay.

Demonstrate:

- Claude invokes Codex automatically.
- Codex invokes Claude automatically.
- The correct sessions receive instructions.
- Both providers perform actual execution.
- Execution results return automatically.
- The originating session can continue automatically.
- No manual message forwarding occurs.

Use real provider sessions.

Mock execution is insufficient.

#### Step 6: Evidence collection

Record:

- Commands executed.
- Installed provider versions.
- Protocol requests and responses.
- Native session identifiers.
- Before-and-after session states.
- Execution lifecycle events.
- Actual execution results.
- Errors.
- Known limitations.
- Integration mode.
- Manual interventions, if any.

Redact secrets and credentials.

Use screenshots or terminal logs where appropriate.

#### Step 7: Feasibility report

Create:

```text
docs/STAGE_0_FEASIBILITY_REPORT.md
```

Include:

1. Documented capabilities.
2. Locally verified capabilities.
3. Desired but unverified behavior.
4. Unsupported capabilities.
5. Successful integration approaches.
6. Failed integration approaches.
7. Recommended architecture.
8. Remaining technical blockers.
9. Required configuration.
10. Security implications.
11. Integration mode for each provider.
12. Final feasibility assessment.

### Stage 0 decision gates

#### Gate A: Full native live-session integration

If both existing live sessions can receive and execute instructions automatically, proceed with native integration as the primary architecture.

#### Gate B: Mixed integration

If one provider supports native live-session activation while the other requires resumed, managed or authorized UI Automation execution, clearly document the difference.

Implement the closest supported behavior without claiming full native integration.

Do not silently substitute an integration mode when the user explicitly requires a live session.

#### Gate C: Relay-managed integration only

If both providers require relay-managed sessions, demonstrate reliable bidirectional communication through those sessions.

Clearly report that arbitrary existing application sessions are not supported.

#### Gate D: Automatic activation unavailable

If automatic execution cannot be established, stop expanding the affected provider adapter and report the technical blocker.

Do not spend significant effort developing dashboards, advanced orchestration or unnecessary infrastructure around an integration that cannot satisfy the core objective.

### Stage 1 — Core relay infrastructure

Implement:

- Rust project foundation.
- Shared daemon.
- Local IPC.
- MCP gateway.
- Session registry.
- Capability registry.
- SQLite persistence.
- Message router.
- Event dispatcher.
- Basic CLI.

Validate with simulated agents, while clearly identifying tests as simulated.

### Stage 2 — Claude integration

Implement the best verified Claude integration mechanism.

Include:

- Session registration.
- Session discovery.
- Automatic instruction delivery.
- Session activation.
- Execution monitoring.
- Result capture.
- Session recovery.
- Capability reporting.

Test using actual Claude sessions.

### Stage 3 — Codex integration

Implement the best verified Codex integration mechanism.

Include:

- Session discovery.
- Native thread registration.
- Automatic instruction submission.
- Execution monitoring.
- Result capture.
- Desktop compatibility handling.
- Capability reporting.

Test using actual Codex Desktop and CLI sessions.

### Stage 4 — Autonomous bidirectional collaboration

Implement:

- High-level agent invocation.
- Automatic recipient activation.
- Automatic result propagation.
- Automatic sender continuation.
- Clarification requests.
- Conversation correlation.
- Synchronous and asynchronous invocation.
- Execution leases.
- Loop prevention.

### Stage 5 — Multi-agent orchestration

Implement:

- Parallel workflows.
- Sequential workflows.
- Task dependencies.
- Project isolation.
- Shared workspace coordination.
- File ownership declarations.
- Optional Git worktree support.

### Stage 6 — Reliability and distribution

Implement:

- Crash recovery.
- Security hardening.
- Performance optimization.
- Automated installation.
- Diagnostics.
- Optional terminal dashboard.
- Documentation.
- Windows executable packaging.

Run formatting, Clippy, compilation and relevant tests after every stage.

---

## 37. Mandatory end-to-end acceptance tests

Final acceptance must use real Codex and Claude provider sessions.

### Test A — Claude invokes Codex

1. Open Claude CLI Session A.
2. Open Codex Desktop Session A.
3. Register both sessions.
4. Leave Codex idle.
5. Enter the following instruction into Claude:

   "Ask the Codex researcher agent to scrape PLA material data from online sources."

6. Verify Claude automatically invokes AgentRelay.
7. Verify the correct Codex session receives the instruction.
8. Verify actual Codex execution begins.
9. Verify real research is performed.
10. Verify research results are captured.
11. Verify results are automatically delivered to Claude.
12. Verify Claude automatically continues its original task.
13. Record the actual integration mode and any manual intervention.

### Test B — Codex invokes Claude

1. Leave Claude idle.
2. Instruct Codex to ask Claude to implement a feature.
3. Verify the correct Claude session receives the instruction.
4. Verify actual execution starts.
5. Verify implementation results are returned.
6. Verify Codex automatically processes the results.

### Test C — Multiple independent sessions

Register at least two Codex sessions and two Claude sessions.

Verify:

- Correct recipient selection.
- No accidental activation of unrelated sessions.
- Alias-based routing.
- Role-based discovery.
- Concurrent execution.
- Independent conversation histories.
- Correct session identity binding.

### Test D — Autonomous clarification

Invoke an agent with an incomplete task.

Verify:

- The recipient can request clarification.
- The originating agent receives the question automatically.
- The originating agent responds.
- The recipient continues automatically.
- The final result reaches the originating agent.

### Test E — Session continuity

Verify that invoked sessions retain:

- Native session identity.
- Previous conversation history.
- Workspace context.
- Project instructions.
- Agent role.

Use a harmless, unique context marker created before invocation to test conversation continuity.

Creation of an unrelated session must not pass this test.

### Test F — Existing visible application integration

Verify that incoming instructions and execution appear in the original targeted Codex Desktop conversation or Claude CLI session.

A successful resumed or headless session must not pass this test as native live-session integration.

### Test G — Busy-session handling

Send an instruction to a currently executing agent.

Verify:

- The instruction is queued or handled through verified native behavior.
- Existing execution is not corrupted.
- The instruction executes when appropriate.
- Duplicate execution turns are not created.

### Test H — Automatic result capture

Complete a task without explicitly calling `relay_complete_task`.

Verify whether the selected provider adapter captures the native final response automatically.

Then repeat with explicit task completion reporting.

Verify that duplicate results are not delivered.

### Test I — Recovery

Restart the daemon while messages are pending.

Verify:

- Messages are preserved.
- Session registration is restored.
- Execution state is reconciled.
- Pending invocations recover safely.
- Completed tasks are not executed again unnecessarily.

### Test J — Security

Verify:

- Unauthorized sessions cannot activate registered agents.
- Cross-project restrictions are enforced.
- Native approval requirements remain functional.
- Emergency stop prevents further automatic execution.
- Malformed messages are rejected.
- Session impersonation is prevented.
- Incoming agent instructions cannot expand authorization boundaries.

### Test K — Infinite conversation prevention

Create a controlled recursive invocation scenario.

Verify:

- Delegation limits are enforced.
- Circular waits are detected.
- Excessive communication is suspended.
- The originating agent receives a meaningful error.

### Test L — Capability accuracy

Attempt an invocation requiring an unsupported integration mode.

Verify:

- The application reports the correct capability limitation.
- No unsupported capability is advertised as successful.
- No unrelated session is silently created.
- No unauthorized fallback is selected.

### Test M — Existing authentication

Verify supported integration modes using the user's existing authenticated provider installations.

Record whether additional authentication, account eligibility or configuration is required.

Do not claim universal authentication compatibility unless verified.

---

## 38. Acceptance evidence rules

The following claims may only be made when supported by actual test evidence:

- Existing Codex Desktop sessions can be activated automatically.
- Existing Claude CLI sessions can be activated automatically.
- Original conversation history is preserved.
- The original visible session receives the instruction.
- Bidirectional autonomous communication works.
- Execution results are captured automatically.
- Results are returned automatically.
- The originating agent continues automatically.
- Existing authentication is reused.
- No manual intervention is required.

A successful API request is not proof of AI execution.

A successful message delivery is not proof that the receiving agent started executing.

A successful provider process startup is not proof that an instruction was processed.

A successful resumed conversation is not proof that an existing live session was controlled.

A successful headless test is not proof of desktop integration.

A successful mock test is not proof of real provider compatibility.

Report acceptance results separately for each provider and integration mode.

Use:

```text
PASS
PARTIAL
FAIL
BLOCKED
NOT_TESTED
```

Include supporting evidence and limitations for every result.

---

## 39. Definition of done

Deliver the following for supported and verified functionality:

- Complete Rust source code.
- Compiled Windows executable.
- MCP server implementation.
- Shared local relay daemon.
- Codex provider adapter.
- Claude provider adapter.
- Session registry.
- Provider capability registry.
- Automatic session activation engine.
- Automatic result capture and propagation.
- Bidirectional communication.
- Multi-session routing.
- Persistent message and invocation storage.
- CLI management interface.
- Automated installation and configuration.
- Agent behavioral instructions.
- Security controls.
- Architecture documentation.
- Installation documentation.
- Troubleshooting documentation.
- Provider capability matrix.
- Stage 0 feasibility report.
- Unit tests.
- Integration tests.
- Real-provider end-to-end test results.
- Performance benchmark report.

Clearly identify any deliverable that remains incomplete, unsupported or blocked.

Do not deliver:

- Placeholder adapters presented as working integrations.
- Mock execution presented as real execution.
- Fabricated provider capabilities.
- Fabricated test results.
- A messaging-only system presented as autonomous agent execution.
- A system requiring constant model-generated inbox polling.
- A system that silently creates unrelated conversations.
- A headless implementation presented as existing desktop integration.

---

## 40. Official technical references

Consult current official documentation before implementing provider adapters.

### OpenAI Codex

Codex App Server:

https://developers.openai.com/codex/app-server/

Codex source code:

https://github.com/openai/codex

Codex SDK:

https://developers.openai.com/codex/sdk/

### Anthropic Claude Code

Claude Code Channels:

https://code.claude.com/docs/en/channels

Claude Code CLI reference:

https://code.claude.com/docs/en/cli-reference

Claude Code programmatic usage:

https://code.claude.com/docs/en/headless

Claude Code hooks:

https://code.claude.com/docs/en/hooks

### Model Context Protocol

MCP specification:

https://modelcontextprotocol.io/specification

Rust MCP SDK:

https://github.com/modelcontextprotocol/rust-sdk

Verify the current locations, feature availability and compatibility of these resources.

Prefer documented and supported interfaces over reverse-engineered internal mechanisms.

---

## 41. Final development instructions

Begin with Stage 0.

Do not immediately implement the complete application before establishing whether automatic provider activation is technically feasible.

The highest priority is proving that an instruction originating from one provider can automatically initiate actual execution in another provider's session.

Investigate Claude Code Channels as the primary Claude live-session integration candidate.

Investigate officially supported Codex Desktop integration interfaces and Codex App Server as the primary Codex integration candidates.

Avoid ConPTY, keyboard simulation and UI Automation until supported native integration approaches have been investigated.

Make reasonable engineering decisions independently.

Document architectural decisions, assumptions, limitations and trade-offs.

Implement functional vertical slices before expanding advanced features.

Do not introduce unnecessary dependencies.

Do not bypass provider security restrictions.

Do not fabricate successful tests.

Do not confuse desired behavior with documented or locally verified provider capabilities.

The ultimate user experience should be as simple as:

**User, in Claude CLI:**

"Ask the Codex researcher agent to scrape PLA material data from online sources."

**Codex Desktop researcher, automatically:**

"Instruction received from Claude Engineer. Researching PLA material properties."

**Claude CLI, automatically after completion:**

"Research results received. Continuing with material database implementation."

This should work bidirectionally, preserve existing sessions where technically supported and require no manual intervention after initial authorization, except for native provider approval requirements.

**Automatic invocation, actual execution, session continuity, automatic result delivery and bidirectional collaboration are the core product objectives.**

**Verified capabilities must determine the implementation. Desired but unsupported behavior must remain explicitly identified as a limitation rather than being misrepresented as completed functionality.**