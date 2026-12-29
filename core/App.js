import React, { useMemo, useState } from "react";
import {
  SafeAreaView, View, Text, Pressable, ScrollView, TextInput,
  StatusBar, StyleSheet, Modal, KeyboardAvoidingView, Platform
} from "react-native";

// Orbi Intent Horizon prototype. This is a disposable presentation shell;
// the trusted policy, scheduler and agent runtime live in Rust services.
const C = {
  bg: "#080C13", panel: "#111A26", panel2: "#162231", line: "#26374A",
  text: "#F3F7FB", muted: "#9AAABC", dim: "#65768A",
  cyan: "#8DE8F0", cyanSoft: "#173B45", lilac: "#BDAAFF",
  green: "#80DDB7", amber: "#F4C77A", red: "#FF8D99"
};

const spaces = [
  { id: "launch", name: "Prepare the launch", kind: "OUTCOME SPACE", state: "MOVING", progress: 68, detail: "Research, product brief and launch timeline" },
  { id: "research", name: "Understand the market", kind: "RESEARCH SPACE", state: "READY", progress: 100, detail: "Evidence collected · synthesis ready" },
  { id: "weekend", name: "Plan the weekend", kind: "PERSONAL SPACE", state: "PAUSED", progress: 32, detail: "Waiting for your preferred dates" }
];

function Eyebrow({ children }) { return <Text style={s.eyebrow}>{children}</Text>; }
function Line() { return <View style={s.line} />; }
function Orb({ active = false, size = 44 }) {
  return <View style={[s.orbFrame, { width: size, height: size, borderRadius: size / 2 }, active && s.orbActive]}>
    <View style={[s.orbRing, { width: size * .72, height: size * .72, borderRadius: size }]}>
      <View style={[s.orbCore, { width: size * .39, height: size * .39, borderRadius: size }, active && s.orbCoreActive]} />
    </View>
  </View>;
}
function State({ label, tone = "cyan" }) {
  const color = tone === "green" ? C.green : tone === "amber" ? C.amber : tone === "lilac" ? C.lilac : C.cyan;
  return <View style={[s.statePill, { borderColor: `${color}55`, backgroundColor: `${color}12` }]}>
    <View style={[s.stateDot, { backgroundColor: color }]} />
    <Text style={[s.stateText, { color }]}>{label}</Text>
  </View>;
}
function Action({ title, onPress, quiet = false }) {
  return <Pressable onPress={onPress} style={[s.action, quiet && s.actionQuiet]}>
    <Text style={[s.actionText, quiet && { color: C.text }]}>{title}</Text>
  </Pressable>;
}
function SpaceRow({ item, onPress }) {
  return <Pressable onPress={onPress} style={s.spaceRow}>
    <View style={s.spaceGlyph}><View style={s.glyphCore} /></View>
    <View style={{ flex: 1, minWidth: 0 }}>
      <View style={s.spaceTitleRow}><Text style={s.spaceName} numberOfLines={1}>{item.name}</Text><Text style={s.arrow}>↗</Text></View>
      <Text style={s.spaceDetail} numberOfLines={1}>{item.detail}</Text>
      <View style={s.progressTrack}><View style={[s.progressFill, { width: `${item.progress}%` }]} /></View>
    </View>
    <Text style={s.spaceState}>{item.state}</Text>
  </Pressable>;
}

export default function App() {
  const [intent, setIntent] = useState("");
  const [overlay, setOverlay] = useState(null);
  const [selectedSpace, setSelectedSpace] = useState(spaces[0]);
  const [listening, setListening] = useState(false);
  const [notice, setNotice] = useState("Your private compute fabric is ready");
  const [approval, setApproval] = useState("pending");
  const [routeMode, setRouteMode] = useState("LOCAL FIRST");

  const activeCount = useMemo(() => spaces.filter(x => x.state === "MOVING").length, []);
  const createSpace = () => {
    const value = intent.trim();
    if (!value) return;
    setSelectedSpace({ id: `new-${Date.now()}`, name: value, kind: "NEW INTENT SPACE", state: "PROPOSAL", progress: 0, detail: "A proposed outcome space · no action taken" });
    setNotice("Intent captured locally · proposal only");
    setOverlay("space");
  };

  const openSpace = (space) => { setSelectedSpace(space); setOverlay("space"); };

  const renderOverlay = () => {
    if (overlay === "lens") return <>
      <Eyebrow>ORBI SYSTEM LENS</Eyebrow>
      <Text style={s.overlayTitle}>Move through the work.</Text>
      <Text style={s.body}>Open a Space, inspect continuity or review the trust boundary. These are lenses over one environment, not separate apps.</Text>
      <View style={s.overlayPanel}>
        {[["spaces", "Spaces", "Outcomes and persistent work contexts"], ["timeline", "Continuity", "Events, provenance and execution history"], ["trust", "Trust", "Data access, authority and compute placement"]].map((item, index) => <React.Fragment key={item[0]}>
          <Pressable style={s.lensRow} onPress={() => setOverlay(item[0])}>
            <View style={s.lensGlyph}><Text style={s.lensGlyphText}>{["◉", "⌁", "◇"][index]}</Text></View>
            <View style={{ flex: 1 }}><Text style={s.spaceName}>{item[1]}</Text><Text style={s.spaceDetail}>{item[2]}</Text></View>
            <Text style={s.arrow}>↗</Text>
          </Pressable>
          {index < 2 ? <Line /> : null}
        </React.Fragment>)}
      </View>
    </>;

    if (overlay === "space") return <>
      <Eyebrow>{selectedSpace.kind}</Eyebrow>
      <Text style={s.overlayTitle}>{selectedSpace.name}</Text>
      <Text style={s.body}>{selectedSpace.detail}</Text>
      <View style={s.overlayPanel}>
        <Text style={s.cardLabel}>OUTCOME FLOW</Text>
        {["Understand the desired outcome", "Assemble only relevant context", "Propose a bounded execution plan", "Verify result and preserve provenance"].map((x, i) => <View style={s.flowRow} key={x}>
          <View style={[s.flowNode, i === 0 && s.flowNodeActive]} />
          <Text style={s.flowText}>{x}</Text>
        </View>)}
        <Text style={s.note}>Prototype state only. No agent, model, external tool or background task is connected yet.</Text>
      </View>
      <Action title="Return to Intent Horizon" onPress={() => setOverlay(null)} quiet />
    </>;

    if (overlay === "spaces") return <>
      <Eyebrow>CONTINUITY</Eyebrow>
      <Text style={s.overlayTitle}>Your Spaces</Text>
      <Text style={s.body}>Outcomes stay together as they move across devices and modes of interaction.</Text>
      <View style={s.overlayPanel}>{spaces.map(item => <React.Fragment key={item.id}><SpaceRow item={item} onPress={() => openSpace(item)} /><Line /></React.Fragment>)}</View>
    </>;

    if (overlay === "trust") return <>
      <Eyebrow>TRUST FABRIC</Eyebrow>
      <Text style={s.overlayTitle}>Authority stays visible.</Text>
      <Text style={s.body}>Models can propose work. Only the Trust Authority can issue capabilities.</Text>
      <View style={s.overlayPanel}>
        <View style={s.trustRow}><Text style={s.trustLabel}>Execution preference</Text><State label={routeMode} /></View>
        <Line />
        <View style={s.trustRow}><Text style={s.trustLabel}>Peer compute</Text><Text style={s.trustValue}>Off until enrolled</Text></View>
        <Line />
        <View style={s.trustRow}><Text style={s.trustLabel}>Cloud egress</Text><Text style={s.trustValue}>No blanket consent</Text></View>
        <Line />
        <View style={s.trustRow}><Text style={s.trustLabel}>Agent authority</Text><Text style={s.trustValue}>Purpose + object + expiry</Text></View>
      </View>
      <Text style={s.note}>These are design principles, not connected device controls in this prototype.</Text>
    </>;

    if (overlay === "timeline") return <>
      <Eyebrow>CONTINUITY LOG</Eyebrow>
      <Text style={s.overlayTitle}>The story of the work.</Text>
      <View style={s.overlayPanel}>
        {["Intent Horizon opened", "Privacy policy model loaded", "No external execution performed"].map((x, i) => <View key={x} style={s.eventRow}>
          <View style={s.eventDot} /><View style={{ flex: 1 }}><Text style={s.spaceName}>{x}</Text><Text style={s.spaceDetail}>{i === 0 ? "This session" : "Prototype event"}</Text></View>
        </View>)}
      </View>
    </>;

    return null;
  };

  return <SafeAreaView style={s.safe}>
    <StatusBar barStyle="light-content" backgroundColor={C.bg} />
    <View style={s.topbar}>
      <View style={s.brandLockup}>
        <Orb size={31} />
        <View><Text style={s.brand}>orbi</Text><Text style={s.brandSub}>INTELLIGENCE, IN MOTION</Text></View>
      </View>
      <Pressable onPress={() => setOverlay("trust")} style={s.trustButton}>
        <View style={s.trustPulse} /><Text style={s.trustButtonText}>TRUST</Text>
      </Pressable>
    </View>

    <ScrollView contentContainerStyle={s.content} showsVerticalScrollIndicator={false}>
      <Eyebrow>INTENT HORIZON · PERSONAL COMPUTE FABRIC</Eyebrow>
      <Text style={s.headline}>Your world,</Text>
      <Text style={[s.headline, { color: C.cyan, marginTop: -7 }]}>moving forward.</Text>
      <Text style={s.intro}>Start with what should happen. Orbi shapes the space, authority and compute around the outcome.</Text>

      <View style={s.composer}>
        <TextInput
          value={intent}
          onChangeText={setIntent}
          placeholder="Describe the outcome…"
          placeholderTextColor={C.dim}
          multiline
          style={s.input}
        />
        <View style={s.composerFoot}>
          <Text style={s.privateHint}>PRIVATE BY DEFAULT · NO ACTION UNTIL AUTHORISED</Text>
          <View style={s.composerActions}>
            <Pressable onPress={() => { setOverlay("voice"); setListening(false); }} style={s.voiceButton}><Orb size={25} /><Text style={s.voiceButtonText}>Speak</Text></Pressable>
            <Pressable onPress={createSpace} style={s.createButton}><Text style={s.createButtonText}>Shape intent ↗</Text></Pressable>
          </View>
        </View>
      </View>

      <View style={s.sectionTop}>
        <View><Eyebrow>IN MOTION</Eyebrow><Text style={s.sectionTitle}>Spaces, not apps.</Text></View>
        <Pressable onPress={() => setOverlay("spaces")}><Text style={s.viewAll}>All spaces ↗</Text></Pressable>
      </View>
      <View style={s.surface}>
        <View style={s.featureHeader}>
          <View style={s.featureOrb}><Orb active size={39} /></View>
          <View style={{ flex: 1 }}><Text style={s.cardLabel}>CURRENT FOCUS</Text><Text style={s.featureName}>Prepare the launch</Text></View>
          <State label="MOVING" tone="green" />
        </View>
        <Text style={s.featureDetail}>Research, product brief and launch timeline</Text>
        <View style={s.progressTrackLarge}><View style={[s.progressFill, { width: "68%" }]} /></View>
        <View style={s.featureFoot}><Text style={s.featureMeta}>3 linked outcomes · 1 worker active</Text><Pressable onPress={() => openSpace(spaces[0])}><Text style={s.viewAll}>Enter Space ↗</Text></Pressable></View>
      </View>

      <View style={s.awaitingHeader}><Eyebrow>AWAITING YOU</Eyebrow><State label={approval === "pending" ? "1 DECISION" : "RESOLVED"} tone={approval === "pending" ? "amber" : "green"} /></View>
      <View style={s.approvalCard}>
        <Text style={s.cardLabel}>EXACT ACTION REVIEW</Text>
        <Text style={s.approvalTitle}>Share the launch summary?</Text>
        <Text style={s.approvalBody}>A proposed message to the product group. Review its content and destination before any send action.</Text>
        {approval === "pending" ? <View style={s.approvalActions}>
          <Pressable onPress={() => setApproval("reviewed")} style={s.approvalPrimary}><Text style={s.approvalPrimaryText}>Review proposal</Text></Pressable>
          <Pressable onPress={() => setApproval("dismissed")} style={s.approvalSecondary}><Text style={s.approvalSecondaryText}>Not now</Text></Pressable>
        </View> : <Text style={s.note}>{approval === "reviewed" ? "Marked for review. No message was sent." : "Dismissed. No message was sent."}</Text>}
      </View>

      <View style={s.lowerLine}>
        <View><Text style={s.lowerTitle}>{activeCount} outcome in motion</Text><Text style={s.lowerMeta}>{notice}</Text></View>
        <Pressable onPress={() => setOverlay("timeline")} style={s.historyButton}><Text style={s.historyGlyph}>⌁</Text></Pressable>
      </View>
    </ScrollView>

    <Pressable onPress={() => setOverlay("lens")} style={s.orbitControl}>
      <Orb size={40} /><Text style={s.orbitControlLabel}>ORBIT</Text>
    </Pressable>

    <Modal visible={!!overlay && overlay !== "voice"} transparent animationType="slide" onRequestClose={() => setOverlay(null)}>
      <View style={s.modalShade}><View style={s.sheet}>
        <View style={s.sheetHandle} />
        <Pressable onPress={() => setOverlay(null)} style={s.close}><Text style={s.closeText}>×</Text></Pressable>
        <ScrollView showsVerticalScrollIndicator={false} contentContainerStyle={{ paddingTop: 18, paddingBottom: 30 }}>
          {renderOverlay()}
        </ScrollView>
      </View></View>
    </Modal>

    <Modal visible={overlay === "voice"} transparent animationType="fade" onRequestClose={() => setOverlay(null)}>
      <KeyboardAvoidingView style={s.modalShade} behavior={Platform.OS === "ios" ? "padding" : undefined}>
        <View style={s.voiceSheet}>
          <View style={s.sheetHandle} />
          <Pressable onPress={() => setOverlay(null)} style={s.close}><Text style={s.closeText}>×</Text></Pressable>
          <Eyebrow>VOICE IS A PEER INTERFACE</Eyebrow>
          <Text style={s.voiceTitle}>{listening ? "Listening state" : "Speak an outcome"}</Text>
          <Text style={s.body}>Voice, visual context and text share the same Intent and Space model.</Text>
          <Pressable onPress={() => setListening(v => !v)} style={s.voiceOrb}><Orb active={listening} size={76} /></Pressable>
          <Text style={s.note}>{listening ? "Listening preview only · microphone not connected" : "Tap the orb to preview the voice state"}</Text>
          <TextInput value={intent} onChangeText={setIntent} placeholder="Or type your intent…" placeholderTextColor={C.dim} style={s.voiceInput} />
          <Action title="Shape this intent" onPress={() => { setOverlay(null); createSpace(); }} />
          <Text style={s.note}>No audio is captured. ASR, TTS and barge-in are not connected.</Text>
        </View>
      </KeyboardAvoidingView>
    </Modal>
  </SafeAreaView>;
}

const s = StyleSheet.create({
  safe: { flex: 1, backgroundColor: C.bg },
  topbar: { height: 66, paddingHorizontal: 20, borderBottomWidth: 1, borderBottomColor: C.line, flexDirection: "row", alignItems: "center", justifyContent: "space-between" },
  brandLockup: { flexDirection: "row", alignItems: "center", gap: 9 }, brand: { color: C.text, fontSize: 23, fontWeight: "800", letterSpacing: -1.2 }, brandSub: { color: C.dim, fontSize: 7, letterSpacing: 1.4, marginTop: -1 },
  orbFrame: { borderWidth: 1, borderColor: "#4B7482", alignItems: "center", justifyContent: "center", backgroundColor: "#10232E" }, orbActive: { borderColor: C.lilac, backgroundColor: "#292441" }, orbRing: { borderWidth: 1, borderColor: C.cyan, alignItems: "center", justifyContent: "center" }, orbCore: { backgroundColor: C.cyan }, orbCoreActive: { backgroundColor: C.lilac },
  trustButton: { flexDirection: "row", alignItems: "center", gap: 7, paddingHorizontal: 11, paddingVertical: 8, borderRadius: 18, borderWidth: 1, borderColor: C.line, backgroundColor: C.panel }, trustPulse: { width: 6, height: 6, borderRadius: 6, backgroundColor: C.green }, trustButtonText: { color: C.muted, fontSize: 9, fontWeight: "800", letterSpacing: 1.1 },
  content: { paddingHorizontal: 19, paddingTop: 23, paddingBottom: 110 }, eyebrow: { fontSize: 8, letterSpacing: 1.65, color: C.cyan, fontWeight: "800" }, headline: { color: C.text, fontSize: 35, lineHeight: 42, fontWeight: "700", letterSpacing: -1.2, marginTop: 10 }, intro: { color: C.muted, fontSize: 12, lineHeight: 19, marginTop: 9, maxWidth: 310 },
  composer: { marginTop: 22, borderWidth: 1, borderColor: "#365365", borderRadius: 20, padding: 14, backgroundColor: C.panel, shadowColor: C.cyan, shadowOpacity: .07, shadowRadius: 18, elevation: 4 }, input: { minHeight: 55, maxHeight: 100, color: C.text, fontSize: 14, lineHeight: 21, textAlignVertical: "top" }, composerFoot: { marginTop: 8 }, privateHint: { color: C.dim, fontSize: 7, letterSpacing: .9 }, composerActions: { flexDirection: "row", alignItems: "center", justifyContent: "space-between", marginTop: 12 }, voiceButton: { flexDirection: "row", alignItems: "center", gap: 7, paddingVertical: 5 }, voiceButtonText: { color: C.muted, fontSize: 10, fontWeight: "600" }, createButton: { backgroundColor: C.cyan, borderRadius: 12, paddingVertical: 11, paddingHorizontal: 15 }, createButtonText: { color: "#07151C", fontSize: 10, fontWeight: "800" },
  sectionTop: { flexDirection: "row", alignItems: "flex-end", justifyContent: "space-between", marginTop: 30, marginBottom: 12 }, sectionTitle: { color: C.text, fontSize: 19, fontWeight: "700", letterSpacing: -.5, marginTop: 5 }, viewAll: { color: C.cyan, fontSize: 9, fontWeight: "700" }, surface: { backgroundColor: C.panel, borderWidth: 1, borderColor: C.line, borderRadius: 18, padding: 14 }, featureHeader: { flexDirection: "row", alignItems: "center", gap: 10 }, featureOrb: { width: 46, height: 46, borderRadius: 15, backgroundColor: C.panel2, alignItems: "center", justifyContent: "center" }, cardLabel: { color: C.dim, fontSize: 7, letterSpacing: 1.3, fontWeight: "800" }, featureName: { color: C.text, fontSize: 14, fontWeight: "700", marginTop: 4 }, statePill: { flexDirection: "row", gap: 5, alignItems: "center", borderWidth: 1, borderRadius: 12, paddingHorizontal: 7, paddingVertical: 4 }, stateDot: { width: 5, height: 5, borderRadius: 5 }, stateText: { fontSize: 7, fontWeight: "800", letterSpacing: .6 }, featureDetail: { color: C.muted, fontSize: 9, marginTop: 12 }, progressTrackLarge: { height: 3, backgroundColor: C.line, borderRadius: 4, overflow: "hidden", marginTop: 13 }, progressFill: { height: "100%", backgroundColor: C.cyan, borderRadius: 4 }, featureFoot: { flexDirection: "row", justifyContent: "space-between", alignItems: "center", marginTop: 12 }, featureMeta: { color: C.dim, fontSize: 8 },
  awaitingHeader: { flexDirection: "row", alignItems: "center", justifyContent: "space-between", marginTop: 24, marginBottom: 10 }, approvalCard: { backgroundColor: "#1A1A22", borderWidth: 1, borderColor: "#51432F", borderRadius: 17, padding: 14 }, approvalTitle: { color: C.text, fontSize: 14, fontWeight: "700", marginTop: 8 }, approvalBody: { color: C.muted, fontSize: 9, lineHeight: 15, marginTop: 6 }, approvalActions: { flexDirection: "row", gap: 8, marginTop: 13 }, approvalPrimary: { backgroundColor: C.amber, paddingHorizontal: 12, paddingVertical: 9, borderRadius: 10 }, approvalPrimaryText: { color: "#19130A", fontSize: 9, fontWeight: "800" }, approvalSecondary: { borderWidth: 1, borderColor: C.line, paddingHorizontal: 12, paddingVertical: 9, borderRadius: 10 }, approvalSecondaryText: { color: C.muted, fontSize: 9, fontWeight: "700" },
  lowerLine: { marginTop: 22, borderTopWidth: 1, borderTopColor: C.line, paddingTop: 14, flexDirection: "row", alignItems: "center", justifyContent: "space-between" }, lowerTitle: { color: C.text, fontSize: 10, fontWeight: "700" }, lowerMeta: { color: C.dim, fontSize: 8, marginTop: 4 }, historyButton: { width: 34, height: 34, borderRadius: 12, borderWidth: 1, borderColor: C.line, alignItems: "center", justifyContent: "center", backgroundColor: C.panel }, historyGlyph: { color: C.cyan, fontSize: 20 },
  orbitControl: { position: "absolute", right: 18, bottom: 22, alignItems: "center", justifyContent: "center", width: 67, height: 67, borderRadius: 34, backgroundColor: "#12202B", borderWidth: 1, borderColor: "#3E6471", shadowColor: C.cyan, shadowOpacity: .2, shadowRadius: 14, elevation: 9 }, orbitControlLabel: { color: C.cyan, fontSize: 6, fontWeight: "800", letterSpacing: 1, marginTop: 2 }, lensRow: { flexDirection: "row", alignItems: "center", gap: 11, paddingVertical: 13 }, lensGlyph: { width: 32, height: 32, borderRadius: 11, backgroundColor: C.cyanSoft, alignItems: "center", justifyContent: "center" }, lensGlyphText: { color: C.cyan, fontSize: 14 },
  spaceRow: { flexDirection: "row", alignItems: "center", gap: 10, paddingVertical: 12 }, spaceGlyph: { width: 30, height: 30, borderRadius: 10, backgroundColor: C.cyanSoft, alignItems: "center", justifyContent: "center" }, glyphCore: { width: 8, height: 8, borderRadius: 8, backgroundColor: C.cyan }, spaceTitleRow: { flexDirection: "row", justifyContent: "space-between", alignItems: "center" }, spaceName: { color: C.text, fontSize: 10, fontWeight: "700" }, arrow: { color: C.cyan, fontSize: 11 }, spaceDetail: { color: C.muted, fontSize: 8, marginTop: 3 }, spaceState: { color: C.dim, fontSize: 7, fontWeight: "800", letterSpacing: .5 }, progressTrack: { height: 2, backgroundColor: C.line, borderRadius: 3, overflow: "hidden", marginTop: 7 },
  line: { height: 1, backgroundColor: C.line }, modalShade: { flex: 1, backgroundColor: "#000A", justifyContent: "flex-end" }, sheet: { maxHeight: "82%", minHeight: "45%", backgroundColor: C.panel, borderTopLeftRadius: 25, borderTopRightRadius: 25, borderWidth: 1, borderColor: C.line, paddingHorizontal: 21, paddingTop: 10 }, sheetHandle: { width: 40, height: 4, borderRadius: 3, backgroundColor: C.dim, alignSelf: "center" }, close: { position: "absolute", top: 10, right: 17, zIndex: 2, width: 30, height: 30, alignItems: "center", justifyContent: "center" }, closeText: { color: C.muted, fontSize: 24 }, overlayTitle: { color: C.text, fontSize: 25, fontWeight: "700", letterSpacing: -.7, marginTop: 10 }, body: { color: C.muted, fontSize: 11, lineHeight: 18, marginTop: 7 }, overlayPanel: { backgroundColor: C.bg, borderWidth: 1, borderColor: C.line, borderRadius: 16, marginTop: 18, padding: 14, marginBottom: 16 }, flowRow: { flexDirection: "row", alignItems: "center", gap: 10, paddingVertical: 10 }, flowNode: { width: 8, height: 8, borderRadius: 8, backgroundColor: C.dim }, flowNodeActive: { backgroundColor: C.cyan }, flowText: { color: C.muted, fontSize: 10 }, note: { color: C.dim, fontSize: 8, lineHeight: 13, marginTop: 12 }, trustRow: { flexDirection: "row", alignItems: "center", justifyContent: "space-between", paddingVertical: 12 }, trustLabel: { color: C.muted, fontSize: 9 }, trustValue: { color: C.text, fontSize: 9, fontWeight: "600" }, eventRow: { flexDirection: "row", alignItems: "center", gap: 10, paddingVertical: 10 }, eventDot: { width: 7, height: 7, borderRadius: 7, backgroundColor: C.cyan },
  voiceSheet: { backgroundColor: C.panel, borderWidth: 1, borderColor: C.line, borderTopLeftRadius: 24, borderTopRightRadius: 24, paddingHorizontal: 22, paddingTop: 14, paddingBottom: 30, alignItems: "stretch" }, voiceTitle: { color: C.text, fontSize: 24, fontWeight: "700", marginTop: 8 }, voiceOrb: { alignSelf: "center", paddingVertical: 22 }, voiceInput: { borderWidth: 1, borderColor: C.line, borderRadius: 12, padding: 12, color: C.text, fontSize: 11, marginTop: 15, marginBottom: 12 }, action: { backgroundColor: C.cyan, paddingVertical: 13, borderRadius: 12, alignItems: "center", marginTop: 5 }, actionQuiet: { backgroundColor: C.panel2, borderWidth: 1, borderColor: C.line }, actionText: { color: "#07151C", fontSize: 10, fontWeight: "800" }
});
