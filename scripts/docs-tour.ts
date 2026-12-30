// Slugs match the simulator captures. Array order sets the reading order.
export const tour: {section:string, slug:string, title:string, summary:string, tips:string[]}[] = [
  {
    section:'Mixer', slug:'mixer-inputs', title:'Inputs 1–8',
    summary:'Balance the first eight inputs against Main LR. Each strip brings the signal meter, pan, level, solo and mute together.',
    tips:[
      'Drag a fader vertically or focus it and use the arrow keys. Hold Shift while dragging for smaller moves.',
      'Select a strip name to open Channel, or jump straight to its EQ, Gate or Comp.',
      'Check the destination above the strips before moving a fader.'
    ]
  },
  {
    section:'Mixer', slug:'mixer-inputs-9', title:'Inputs 9–16',
    summary:'Choose 9–16 to reach the second input bank. The chain icon beside a channel number marks a stereo pair.',
    tips:[
      'Use [ and ] to move between banks. Switching banks returns the faders to Main LR.',
      'Check Stereo link preferences in Settings to see which controls move together.',
      'Double-click a pan control to center it.'
    ]
  },
  {
    section:'Mixer', slug:'mixer-all', title:'All inputs',
    summary:'Scan all 16 inputs in channel order to compare levels and spot active solos or mutes.',
    tips:[
      'Scroll horizontally to reach off-screen strips. The master stays at the right.',
      'Use Reset peaks or press R to start a fresh meter comparison.',
      'Select Clear solo in the footer to release all active solos on the mixer.'
    ]
  },
  {
    section:'Mixer', slug:'mixer-returns', title:'Returns',
    summary:'Blend stereo playback and the four FX returns into the mix. Each return has its own level and pair of meters.',
    tips:[
      'Select a return’s EQ graph to shape the processed signal.',
      'Use Sends on faders to add a return to a bus. Check for feedback paths before raising the send.'
    ]
  },
  {
    section:'Mixer', slug:'mixer-buses', title:'Bus masters',
    summary:'Adjust the overall level of each of the six bus mixes. A bus master affects every source feeding that bus.',
    tips:[
      'To change one instrument in a monitor mix, select an input bank and choose the bus under Sends on faders.',
      'Open a bus in Channel to inspect its stereo link, EQ, compressor and insert.',
      'Check Routing → Outputs to see which physical output carries the bus.'
    ]
  },
  {
    section:'Mixer', slug:'mixer-fx-sends', title:'FX send masters',
    summary:'Control the combined signal feeding each of the four FX slots in send mode.',
    tips:[
      'Use Channel → Sends to adjust how much of a single source enters the effect.',
      'Use Returns to set the processed level in the mix.',
      'If a slot is quiet, check its routing mode and both the send and return switches in Effects.'
    ]
  },
  {
    section:'Mixer', slug:'mixer-dcas', title:'DCA groups',
    summary:'Move a group of assigned strips together while preserving their relative fader settings.',
    tips:[
      'Select a DCA name to review or change its members in Config.',
      'A red outline on a channel’s Mute button can indicate a mute inherited from a DCA or mute group.'
    ]
  },
  {
    section:'Mixer', slug:'mixer-sends-on-faders', title:'Sends on faders',
    summary:'Choose a bus or FX send above an input or return bank. The strip faders now adjust contributions to that destination.',
    tips:[
      'The master on the right follows the selected destination.',
      'A subgroup assignment shows In or Out in place of a send level.',
      'Return to Main LR to change a channel mute. It affects the channel across mixes.'
    ]
  },
  {
    section:'Mixer', slug:'mixer-layers', title:'Custom layers',
    summary:'Use the plus button beside the banks to build a view with just the strips you need.',
    tips:[
      'Choose strips in display order. Select one again to remove it.',
      'Give the layer a unique name and choose Save layer. This browser stores the layout locally.',
      'To edit a saved layer, open it and select the plus button again.'
    ]
  },
  {
    section:'Mixer', slug:'mixer-level', title:'Exact fader level',
    summary:'Select the number below a fader to enter a level in dB.',
    tips:[
      'Enter a value from −90 to +10 dB or choose a preset. The −∞ preset lowers the fader fully.',
      'Check the strip name and any send number in the dialog title before choosing Apply level.',
      'Cancel closes the dialog without sending the new level.'
    ]
  },
  {
    section:'Mixer', slug:'mix-history', title:'Mix history',
    summary:'Open the history icon beside the lock to review the last 50 supported input edits in this tab. The preview shows what Undo or Redo will change.',
    tips:[
      'History covers input faders, mutes, pan, EQ, gates and compressors. Check each row for linked inputs before using Undo or Redo on the live mix.',
      'If another operator changed a setting or link, the buttons stay disabled until the expected values match.',
      'Clear history forgets the edits and leaves the mix unchanged. Reconnecting or recalling a scene also clears this history.'
    ]
  },
  {
    section:'Mixer', slug:'mixer-phone', title:'Mixer on a phone',
    summary:'Swipe across the strips to reach more channels. The top row of icons opens the same views as the desktop console.',
    tips:[
      'Swipe over the strip labels to avoid dragging a fader.',
      'Tap the pointer icon for finer adjustments or the padlock to prevent edits on this screen.',
      'In other views, tap LR to open the Main LR strip.'
    ]
  },
  {
    section:'Channel', slug:'channel-config', title:'Strip configuration',
    summary:'Choose a strip to set its name, color, group assignments and insert. The available tabs and controls follow the strip type.',
    tips:[
      'Use the arrows beside the strip selector to move between strips. Left and Right on the tab bar switch sections.',
      'Gain affects every channel using that input. Check connected equipment and mute main, AUX and monitor outputs before enabling +48 V.',
      'Changing a stereo link can overwrite settings on both strips.'
    ]
  },
  {
    section:'Channel', slug:'channel-gate', title:'Gate and ducking',
    summary:'Control when an input opens or attenuates. Mode offers a gate, three expansion ratios and ducking.',
    tips:[
      'Set Threshold to the trigger level and Range to the amount of attenuation.',
      'Adjust Attack, Hold and Release while listening to note beginnings and tails.',
      'Choose Self to trigger from this input, or use Sidechain and Filter to isolate another trigger.'
    ]
  },
  {
    section:'Channel', slug:'channel-eq', title:'Parametric EQ',
    summary:'Drag a numbered point horizontally for frequency and vertically for gain. Inputs and returns have four bands while buses and Main LR have six.',
    tips:[
      'Choose the band and filter shape, then use Q to adjust the width of a bell filter.',
      'The curve estimates the EQ response. Select Use as RTA source to overlay the spectrum and change the shared analyzer source.',
      'Double-click Gain to return the selected band to 0 dB.'
    ]
  },
  {
    section:'Channel', slug:'channel-comp', title:'Compression and expansion',
    summary:'Choose Compressor or Expander, then set the threshold, ratio and detector. The vertical line marks the threshold on the estimated response curve.',
    tips:[
      'Watch Gain reduction in dB as the signal crosses the threshold. A dash means the reading is unavailable.',
      'Adjust Attack and Release to change how quickly the processor responds.',
      'Use Makeup to balance the output level and Mix to blend in the original signal.'
    ]
  },
  {
    section:'Channel', slug:'channel-sends', title:'Channel sends',
    summary:'See how one input or return feeds all six buses and four FX sends.',
    tips:[
      'Choose where the signal leaves the channel in the Tap menu. A pre-fader send stays steady when the main channel fader moves.',
      'Post fader follows the channel level, which is useful for effects that should follow the dry mix.',
      'Choosing Subgroup on a bus replaces the level control with a Group assignment.'
    ]
  },
  {
    section:'Channel', slug:'channel-processing', title:'A/B & presets',
    summary:'Open A/B & presets on an input. Choose EQ, Gate, Compressor or All processing, then capture two versions to compare.',
    tips:[
      'Capture A, close the dialog, edit the strip and capture B. Choose Review A to inspect the differences. Apply processing changes the live mix.',
      'Changing the input or scope, leaving Channel or reconnecting clears the captures.',
      'Name and save a preset to reuse the current settings on other inputs in this browser. Review linked inputs before applying it. Input gain, sidechain sources, fader levels and routing stay unchanged.'
    ]
  },
  {
    section:'Channel', slug:'channel-graphic-eq', title:'Graphic EQ',
    summary:'On a bus or Main LR, choose Graphic under Mode to adjust 31 fixed frequency bands from 20 Hz to 20 kHz.',
    tips:[
      'Read the frequency above each slider and its gain in dB below. The midpoint is 0 dB.',
      'Scroll across the bank on a narrow display or use Tab to focus individual sliders.'
    ]
  },
  {
    section:'Channel', slug:'channel-true-eq', title:'True EQ',
    summary:'Choose True EQ in the output’s EQ tab to use the mixer’s alternate graphic equalizer mode.',
    tips:[
      'Graphic and True EQ share the strip’s band settings. Check the existing gains before switching modes.',
      'This EQ belongs to the selected bus or Main LR and leaves all four FX slots available.'
    ]
  },
  {
    section:'Analyzer', slug:'analyzer', title:'Spectrum and waterfall',
    summary:'The upper plot shows the mixer’s 100-band real-time analyzer. The waterfall adds each new reading at the top so you can follow changes over time.',
    tips:[
      'Choose an RTA source and a pre- or post-EQ tap. Other controllers share the source.',
      'Use Peak to inspect transients or RMS to follow sustained energy.',
      'Decay uses the mixer’s normalized scale. Adjust the display floor to reveal quieter signals. Freeze holds the plots locally until you resume or change the source, scale or analyzer settings.',
      'View history opens Insights. Changing the shared analyzer selection starts a new spectrum measurement.'
    ]
  },
  {
    section:'Insights', slug:'insights', title:'Meter history and findings',
    summary:'Choose the last 15, 30 or 60 seconds and inspect an input. Insights reads mixer telemetry without capturing audio or changing the mix.',
    tips:[
      'Check Meter coverage first. Stripes mark gaps and a dash means there is too little evidence. The dashed line shows the peak in the preceding window when available.',
      'Compare peaks, dynamics reduction and gate activity over similar passages. A measured finding describes reported values. Inferred findings rely on indirect evidence.',
      'The shared analyzer and channel detail replies omit source IDs. A persistent peak can be a sustained note. Listen before making EQ or compressor decisions.',
      'Export report saves the current window as JSON with channel names. Compare report opens a previous export locally. Check the source and play the same material.'
    ]
  },
  {
    section:'Routing', slug:'routing-inputs', title:'Input patch',
    summary:'Read across a channel row to find the physical input feeding it. The highlighted dot marks the current patch.',
    tips:[
      'Select the channel name to inspect its Config tab.',
      'Check connected equipment and monitor levels before confirming a new input.',
      'A studio profile with external returns locks the input patch to protect the configured signal paths.'
    ]
  },
  {
    section:'Routing', slug:'routing-outputs', title:'Output patch',
    summary:'Trace the four AUX outputs, Main L and R, and the two channels feeding the USB recorder.',
    tips:[
      'Choose a Source for each destination. AUX and USB also offer a Tap menu.',
      'Check whether the chosen tap follows mute and fader changes before repatching.',
      'Confirm the left and right sources separately when preparing a stereo recording.'
    ]
  },
  {
    section:'Routing', slug:'routing-signal-flow', title:'Signal flow',
    summary:'Select an input or return to trace its configured paths through Main LR, buses and FX sends. The diagram also shows direct output patches.',
    tips:[
      'Read each row from left to right. Check the tap and send level or subgroup assignment, then the destination switch and output patch.',
      'Patches remain visible when a send is off. Check DCA assignments, mute groups and master levels separately.',
      'Unknown means the mixer has yet to report a setting. Even a complete path cannot confirm a cable or an audible signal.'
    ]
  },
  {
    section:'Routing', slug:'routing-groups', title:'DCA and mute assignments',
    summary:'Use the matrix to see which input channels belong to each group. Each highlighted cell represents a membership.',
    tips:[
      'D1–D4 assign channels to the four DCA faders. M1–M4 assign them to the footer’s mute buttons.',
      'Check the current group level and mute state before changing membership. Selecting a cell changes the assignment immediately.'
    ]
  },
  {
    section:'Routing', slug:'routing-monitor', title:'Monitor and headphones',
    summary:'Choose what you hear through the mixer’s headphones and how channel and bus solos are monitored.',
    tips:[
      'PFL listens before the fader. AFL follows the fader level.',
      'Check Phones and Trim before changing sources. Use Mono to check the monitor mix. Dim temporarily lowers the listening level by the selected amount.',
      'To give a musician control of a monitor mix, open Settings → Sessions.'
    ]
  },
  {
    section:'Routing', slug:'routing-studio', title:'Stereo send builder',
    summary:'Build a stereo feed for a linked AUX 1–2 or 3–4 pair. Select inputs, returns or a blend, then set the source tap and send level.',
    tips:[
      'Link the two buses before applying sends. Check the pair in Channel → Config.',
      'Verify that the return guard matches the physical cables. XR Mix cannot detect unlisted feedback paths.',
      'Replace sends clears unselected sources on the pair. Clear sends removes all sends and subgroup assignments on that pair.',
      'Check the output status first. Bus mutes and master levels stay unchanged.'
    ]
  },
  {
    section:'Routing', slug:'routing-update', title:'Update selected sends',
    summary:'In Studio, select just the sources you want to adjust on a linked AUX pair. Update selected preserves the other sends in that monitor mix.',
    tips:[
      'Choose a default tap and send level. Set a different tap, level or pan on an individual row as needed. Linked inputs keep their pan settings.',
      'Use defaults returns a row to the shared tap and level and keeps its existing pan.',
      'Read the confirmation before applying the changes. Changing a tap briefly cuts that send and can remove a subgroup assignment.'
    ]
  },
  {
    section:'Routing', slug:'soundcheck', title:'Input soundcheck',
    summary:'In Studio, start the 15-second soundcheck and play the loudest passage. Keep the view open while it captures peaks across all 16 inputs.',
    tips:[
      'The shaded band marks −18 to −12 dBFS. Review weak signals, peaks near clipping and linked pairs that differ by at least 6 dB.',
      'Select an input to open its configuration. The check itself leaves gain, routing and mutes unchanged.',
      'Reset returns to live tracking. If meter data drops out, restart the check once readings resume.',
      'Review telemetry opens the latest rolling window in Insights and clears the held peaks. The host continues measuring while you review.'
    ]
  },
  {
    section:'Effects', slug:'fx-rack', title:'Effects rack',
    summary:'Select a slot by name to open its controls. The arrow beside each slot lists all 61 algorithms by category.',
    tips:[
      'Changing the algorithm resets that slot. Explore replacements in the simulator first.',
      'Select a value under a knob or fader to preview the closest supported setting. Unavailable parameters show a dash.',
      'Check Send or Insert before changing levels. The routing meters show the stereo FX return in dBFS.'
    ]
  },
  {
    section:'Scenes', slug:'scenes', title:'Scenes and snapshots',
    summary:'Save mix settings on the host and select a scene to compare it with the current mix. Each row shows the current value followed by the saved value.',
    tips:[
      'Uncheck changes you want to skip. Confirming Recall applies the selected changes immediately and may also affect linked strips.',
      'Routing, headamps, stereo links, FX algorithms and recorder transport stay unchanged.',
      'Use Export and Import to move scenes as JSON. Admins can use Backup and recovery to create a new scene without changing the mix.',
      'Expand Hardware snapshots to see which settings each snapshot recalls, if the mixer reports them. Renaming a slot updates its name on the mixer immediately.'
    ]
  },
  {
    section:'USB', slug:'usb', title:'Stereo USB recorder',
    summary:'Control stereo WAV recording and playback on the mixer’s flash drive. The display shows the file, transport state and timing reported by the mixer.',
    tips:[
      'Verify that the drive is mounted and check both recorder sources under Routing → Outputs.',
      'Watch Record L and R for incoming levels, and Play L and R during playback.',
      'The network carries controls and meters. Recordings stay on the mixer’s USB drive.'
    ]
  },
  {
    section:'Agents', slug:'agents', title:'Agent access',
    summary:'Admins can review MCP permissions, pending changes and recent activity. Agent writes start disarmed.',
    tips:[
      'With an advisor configured, choose Allow proposals only to review suggestions while direct agent writes stay disabled.',
      'Arm for 15 minutes allows agents with operator permissions to edit the mix directly. Advisors can only propose processing changes.',
      'Review the evidence, limitations and every proposed change. Approval applies the whole request to the live mix. Pending requests expire within two minutes.',
      'Disarm stops further agent edits and clears pending requests. Changes already sent stay in place.'
    ]
  },
  {
    section:'Settings', slug:'settings', title:'Connection and preferences',
    summary:'Check the XR Mix build, mixer model, firmware and connection state. The parameter and meter counts show how much data the browser has received.',
    tips:[
      'Set Peak hold and Clip alert for this browser. Choose Until reset to keep peak marks visible until you clear them.',
      'Stereo link preferences determine which controls follow a linked partner. Configure individual pairs in Channel → Config.',
      'Enable Automix X or Y here and assign individual channels and weights in Config.'
    ]
  },
  {
    section:'Settings', slug:'sessions', title:'Guest invitations',
    summary:'Admins can invite a browser as a Viewer, Operator or Monitor. Give each invitation a recognizable name so you can revoke it individually.',
    tips:[
      'Viewers can inspect the console. Operators can edit the mix, routing, scenes and USB transport.',
      'Monitor requires one confirmed unlinked bus. Unavailable pairs show whether they are stereo linked or their link status is unknown.',
      'Share the QR code, private link or eight-digit code with the intended guest only. Each invitation works once and expires in five minutes.',
      'Cancel an unused invitation or choose Revoke to end an active session.'
    ]
  },
  {
    section:'Settings', slug:'terminal', title:'Host terminal dashboard',
    summary:'The host terminal shows the connection, browser sessions and agent permissions. Press O to open the console. The simulator opens directly as a demo admin.',
    tips:[
      'On a live host, pair the first local browser with the eight-digit code. Press P to issue a fresh code or H to hide it.',
      'Use 1 through 4 to review proposals, agents, activity and sessions. Tab cycles through the views.',
      'In Sessions, use the arrows to select a browser or invitation. Press V and then Enter to revoke it.',
      'Y allows proposals only. W also allows operators to write directly. X disarms all agents immediately. Browser controls and changes already sent remain in effect.'
    ]
  },
  {
    section:'Settings', slug:'pairing', title:'Browser pairing',
    summary:'To switch sessions, choose Enter a code in Settings or open a private invitation link. Check the eight digits and select Connect.',
    tips:[
      'For host admin access, use the local console on the server computer and the code from its terminal dashboard.',
      'Guests should request a fresh invitation from the host if their code expires.',
      'Switching sessions affects all tabs for this address in the same browser profile. Use a private window to try another role.'
    ]
  },
  {
    section:'Monitor', slug:'monitor', title:'Personal monitor mix',
    summary:'A Monitor guest adjusts input sends to one assigned bus. The bus number and name at the top identify the mix.',
    tips:[
      'Switch between 1–8 and 9–16 to reach every input. The meters show input signals and the faders set send levels.',
      'Linked inputs can move together. Subgroup assignments, bus masters, Main LR and FX stay outside guest control.',
      'If the bus becomes stereo linked, edits stop. Ask the host for an unlinked bus.'
    ]
  },
  {
    section:'Monitor', slug:'monitor-phone', title:'Monitor mix on a phone',
    summary:'Keep the personal mix open on a phone and swipe across the channel labels to find an input.',
    tips:[
      'Tap the pointer icon for smaller adjustments, or tap a fader reading to enter a level in dB.',
      'Lock this screen between adjustments. Other browsers can still change the shared mix.',
      'Choose Leave session to sign this browser out. You’ll need a fresh invitation to reconnect.'
    ]
  }
]
