# Changelog

See [GitHub Releases](https://github.com/arai-engineering/xr-mix/releases) for subsequent updates and downloads.

## 0.1.0

- Run the XR16 and XR16W browser console, terminal dashboard and MCP service from one executable on Apple Silicon macOS, Linux x86-64 or Windows x64.
- Explore the simulated console with `xr-mix serve --demo --open`. The simulator sends no mixer traffic.
- Find a mixer, review local scene differences and run a 15-second input soundcheck. Studio profiles protect configured external return paths.
- Edit the four FX slots with controls for 61 algorithms. Available controls depend on firmware and the parameters reported by the mixer.
- Review agent proposals in the terminal and press **X** to disarm agent writes. Disarming leaves audio levels unchanged.
- From the host browser, create separate invitations for viewers, mixer operators and musicians on a single unlinked monitor bus. Guests join with a one-time code, link or QR. Manage individual connections from Settings or the terminal's Sessions view.
- Keep existing browser cookies as mixer operators until their original expiry. To administer sessions or agents after upgrading, pair the host browser with a fresh terminal code. Previously issued unused codes expire on upgrade.
- Center dropdown arrows and allow more space for effect and bus names on smaller screens.

The new session flow was checked in simulation. Verify the LAN certificate, phone connection and assigned bus on your hardware before a live session.
