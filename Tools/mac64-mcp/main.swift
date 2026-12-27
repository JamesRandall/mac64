import Foundation
import C64Agent
import C64Kit

let help = """
mac64-mcp: Mac64 for AI agents (MCP) and editors (DAP), over standard input and output.

  mac64-mcp --attach        Drive the C64 in the Mac64 window (the app must be open)
  mac64-mcp                 Drive a C64 of its own, without a window
  mac64-mcp --dap           Be a debug adapter, for VS Code and other editors
  mac64-mcp --dap --attach  …debugging in the Mac64 window
"""

let arguments = Array(CommandLine.arguments.dropFirst())
func fail(_ s: String) -> Never { FileHandle.standardError.write(Data((s + "\n").utf8)); exit(1) }

if arguments.contains("--help") || arguments.contains("-h") {
    print(help)
} else if arguments.contains("--attach"), arguments.contains("--dap") {
    do { try DAPRelay.run() } catch { fail(error.localizedDescription) }
} else if arguments.contains("--attach") {
    MCPServer(tools: AppConnection(), instructions: agentInstructions).run()
} else {
    do {
        let machine = try HeadlessMachine(roms: AgentPaths.rom("c64.rom").flatMap { try? Data(contentsOf: $0) } ?? { fail("Can’t find the C64’s ROMs.") }())
        _ = try machine.advance(seconds: 3, input: nil)
        if arguments.contains("--dap") {
            DAPServer(machine: machine).run()
        } else {
            MCPServer(tools: C64Tools(machine: machine), instructions: agentInstructions).run()
        }
    } catch { fail(error.localizedDescription) }
}
