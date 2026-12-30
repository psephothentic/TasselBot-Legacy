import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const file = (path: string) => readFile(new URL(path, import.meta.url), "utf8");
const [entryStyleSource, tokenSource, baseSource, motionSource, shellSource, conversationSource, runtimeStyleSource, controlsSource] = await Promise.all([
  file("../src/styles.css"),
  file("../src/styles/tokens.css"), file("../src/styles/base.css"), file("../src/styles/motion.css"),
  file("../src/styles/shell.css"), file("../src/styles/conversation.css"), file("../src/styles/runtime.css"), file("../src/styles/controls.css"),
]);
const [avatarSource, actionMenuSource, dialogSource, composerSource, messageSource, markdownSource] = await Promise.all([
  file("../src/components/teammates/Avatar.tsx"), file("../src/components/primitives/ActionMenu.tsx"),
  file("../src/components/primitives/Dialog.tsx"), file("../src/components/conversations/Composer.tsx"),
  file("../src/components/conversations/MessageItem.tsx"), file("../src/components/conversations/MarkdownContent.tsx"),
]);
const [avatarAdapterSource, oldAvatarSource, oldAvatarCoreSource, htmlSource] = await Promise.all([
  file("../src/components/teammates/avatarAdapter.ts"),
  file("../src/vendor/old-tassel/ui-web/tassel-avatar.tsx"),
  file("../src/vendor/old-tassel/core/avatars/tassel-avatar.ts"),
  file("../index.html"),
]);
const [appSource, workspaceHookSource, sidebarSource, inspectorSource, tauriHostSource, mainSource] = await Promise.all([
  file("../src/app/App.tsx"), file("../src/runtime/useRuntimeWorkspace.ts"),
  file("../src/components/navigation/WorkspaceSidebar.tsx"), file("../src/components/teammates/TeammateInspector.tsx"),
  file("../src-tauri/src/lib.rs"), file("../src/main.tsx"),
]);
const [providerSettingsSource, activitySource, markerObjectiveSource, teammateEditorSource] = await Promise.all([
  file("../src/components/settings/ProviderSettingsPanel.tsx"), file("../src/components/activity/ActivityDialog.tsx"),
  file("../src/components/activity/MarkerObjectiveDialog.tsx"), file("../src/components/teammates/TeammateEditorDialog.tsx"),
]);

test("approved Grok-derived neutral surfaces and avatar colors are centralized for both appearances", () => {
  assert.match(tokenSource, /--surface-canvas:\s*#fcfcfc/);
  assert.match(tokenSource, /--surface-sidebar:\s*#f7f7f7/);
  assert.match(tokenSource, /--surface-canvas:\s*#070707/);
  assert.match(tokenSource, /--surface-sidebar:\s*#111111/);
  assert.match(tokenSource, /--avatar-purple:\s*#895cf5/);
  assert.match(tokenSource, /--avatar-teal:\s*#55b9a7/);
  assert.doesNotMatch(avatarSource, /\sstyle=/);
});

test("form controls reset WebKit-native paint and the document follows the selected appearance", () => {
  assert.match(baseSource, /-webkit-appearance:\s*none/);
  assert.match(baseSource, /appearance:\s*none/);
  assert.match(appSource, /onAppearance=\{workspace\.setAppearance\}/);
});

test("reduced motion disables nonessential motion and interactive state transitions", () => {
  assert.match(motionSource, /prefers-reduced-motion:\s*reduce/);
  assert.match(motionSource, /animation:\s*none\s*!important/);
  assert.match(motionSource, /transition:\s*none\s*!important/);
  assert.match(runtimeStyleSource, /prefers-reduced-motion:\s*reduce/);
});

test("the native window keeps one roster scroll owner and one transcript scroll owner", () => {
  assert.doesNotMatch(baseSource, /min-width:\s*900px/);
  assert.doesNotMatch(baseSource, /min-height:\s*620px/);
  assert.match(shellSource, /\.app-shell\s*\{[^}]*min-height:\s*0/s);
  assert.match(shellSource, /\.sidebar\s*\{[^}]*min-height:\s*0/s);
  assert.match(shellSource, /\.sidebar-footer\s*\{[^}]*flex:\s*0 0 auto/s);
  assert.match(shellSource, /\.roster-scroll\s*\{[^}]*overflow-y:\s*auto/s);
  assert.match(conversationSource, /\.transcript\s*\{[^}]*overflow-y:\s*auto/s);
  assert.match(conversationSource, /\.composer\s*\{[^}]*flex:\s*0 0 auto/s);
  assert.match(runtimeStyleSource, /\.workspace-unavailable[^}]*grid-row:\s*1 \/ span 2/s);
});

test("the inspector remains an overlay at compact widths and closes from Escape safely", () => {
  assert.match(shellSource, /@media\s*\(max-width:\s*1220px\)/);
  assert.match(shellSource, /\.inspector\s*\{[^}]*position:\s*absolute/s);
  assert.match(actionMenuSource, /DropdownMenuContent/);
  assert.match(actionMenuSource, /Base UI menu owns focus/);
});

test("menus and dialogs preserve keyboard ownership through their exit transitions", async () => {
  assert.match(actionMenuSource, /DropdownMenuTrigger/);
  assert.match(await file("../src/vendor/rakazo/ui-web/components/ui/dropdown-menu.tsx"), /Menu as MenuPrimitive/);
  assert.match(dialogSource, /useExitPresence\(open, dialogExitDurationMs\)/);
  assert.match(dialogSource, /Dialog as RakazoDialog/);
  assert.match(dialogSource, /onOpenChange=\{setOpen\}/);
});

test("dialog motion preserves Rakazo's fixed centering and teammate editor content owns its scroll area", () => {
  assert.match(entryStyleSource, /@import\s+["']tailwindcss["']/);
  assert.match(motionSource, /@keyframes dialog-enter\s*\{[^}]*transform:\s*translate\(-50%,\s*calc\(-50% \+ 4px\)\)[^}]*\}[^}]*transform:\s*translate\(-50%,\s*-50%\)/s);
  assert.match(controlsSource, /\.teammate-editor-dialog\s*\{[^}]*max-height:\s*min\(680px,\s*calc\(100dvh - 48px\)\)/s);
  assert.match(controlsSource, /\.teammate-editor-fields\s*\{[^}]*min-height:\s*0[^}]*overflow-y:\s*auto/s);
  assert.match(controlsSource, /\.teammate-editor-fields\s*\{[^}]*scroll-padding-block:\s*12px/s);
  assert.match(controlsSource, /\.teammate-editor-form\s*\{[^}]*overflow:\s*hidden/s);
});

test("avatars use Old Tassel's authored shape and state system with visibility-aware motion", async () => {
  assert.match(avatarSource, /TasselAvatar/);
  assert.match(avatarSource, /state=\{currentActivity\}/);
  assert.match(avatarSource, /TASSEL_SHAPE_FOR_AVATAR/);
  assert.match(avatarAdapterSource, /orb:\s*"halo"/);
  assert.match(avatarAdapterSource, /triangle:\s*"solstice"/);
  assert.match(oldAvatarSource, /useAvatarMotionVisibility/);
  assert.match(oldAvatarSource, /data-paused=\{!visible \|\| reducedMotion \|\| !motion\}/);
  assert.match(oldAvatarSource, /state\?: TasselAvatarState/);
  assert.match(oldAvatarCoreSource, /eyeCenter:\s*\{ x: number; y: number \}/);
  assert.match(avatarSource, /avatarPresentation\(teammate\.profile\.avatar\)/);
  assert.match(avatarSource, /data-activity-source=\{activitySource\}/);
  assert.match(avatarSource, /activitySource = "runtime"/);
  assert.match(await file("../src/vendor/old-tassel/ui-web/tassel-avatar.css"), /prefers-reduced-motion:\s*no-preference/);
  assert.match(await file("../src/vendor/old-tassel/ui-web/tassel-avatar.css"), /data-paused="true"/);
});

test("boot and disconnected runtime states remain visible instead of presenting a blank or false disconnect", () => {
  assert.match(htmlSource, /TasselBot is starting/);
  assert.match(appSource, /connection === "connecting" \? "Connecting to the authenticated local runtime…"/);
  assert.match(sidebarSource, /connection === "connecting" \? "Connecting to runtime…"/);
});

test("teammate creation and editing save the Rust runtime profile rather than local fixture state", () => {
  assert.match(workspaceHookSource, /runtimeApi\.saveTeammate/);
  assert.match(workspaceHookSource, /runtimeApi\.archiveTeammate/);
  assert.match(appSource, /<TeammateEditorDialog/);
  assert.match(sidebarSource, /onCreateTeammate/);
  assert.match(inspectorSource, /onCustomize/);
  assert.doesNotMatch(appSource, /fixtureTeammates|createLocalFixture|appendLocalMessage/);
});

test("teammate form handlers read DOM values before scheduling functional React updates", () => {
  assert.doesNotMatch(teammateEditorSource, /setProfile\(\(current\) => \(\{[^}]*event\.currentTarget/);
  assert.match(teammateEditorSource, /const name = event\.currentTarget\.value;\s*setProfile\(\(current\) => \(\{ \.\.\.current, name \}\)\)/);
  assert.match(teammateEditorSource, /const role = event\.currentTarget\.value;\s*setProfile\(\(current\) => \(\{ \.\.\.current, role \}\)\)/);
  assert.match(teammateEditorSource, /const markerEnabled = event\.currentTarget\.checked;\s*setProfile\(\(current\) => \(\{ \.\.\.current, marker_enabled: markerEnabled \}\)\)/);
});

test("conversation content uses durable runtime records and exposes guarded actions", () => {
  assert.match(workspaceHookSource, /runtimeApi\.sendMessage/);
  assert.match(workspaceHookSource, /runtimeApi\.watchMessage/);
  assert.match(workspaceHookSource, /runtimeApi\.stopMessage/);
  assert.match(workspaceHookSource, /runtimeApi\.repeatMessage/);
  assert.match(messageSource, /Copy message/);
  assert.match(messageSource, /Retry response/);
  assert.match(messageSource, /Regenerate response/);
  assert.match(composerSource, /onSend\(conversationId, text\)/);
  assert.match(composerSource, /onStop\(streamingMessage\.id\)/);
  assert.doesNotMatch(messageSource, /localOnly|fixture/);
});

test("Markdown uses Rakazo's GFM renderer, streamed block handling, and safe table, math and diagram paths", async () => {
  assert.match(markdownSource, /ChatMarkdown/);
  assert.match(markdownSource, /lazy\(async \(\) =>/);
  assert.match(markdownSource, /import\("\.\.\/\.\.\/vendor\/rakazo\/chat-ui\/markdown\.web"\)/);
  const rakazoMarkdown = await file("../src/vendor/rakazo/chat-ui/markdown.web.tsx");
  assert.match(rakazoMarkdown, /from "react-markdown"/);
  assert.match(rakazoMarkdown, /from "remark-gfm"/);
  assert.match(rakazoMarkdown, /MarkdownTable/);
  assert.match(rakazoMarkdown, /streaming/);
  assert.match(await file("../src/vendor/rakazo/chat-ui/markdown-math.web.tsx"), /trust: false/);
  assert.match(await file("../src/vendor/rakazo/chat-ui/mermaid.ts"), /securityLevel: "strict"/);
});

test("selection epochs, runtime instance IDs and revisions reject stale conversation state", () => {
  assert.match(workspaceHookSource, /pageEpoch\.current/);
  assert.match(workspaceHookSource, /selectionRef\.current\.conversationId !== conversationId/);
  assert.match(workspaceHookSource, /page\.runtime_instance_id/);
  assert.match(workspaceHookSource, /messageRevisions\.current\.clear\(\)/);
  assert.match(workspaceHookSource, /message\.revision < previousRevision/);
  assert.match(workspaceHookSource, /visibilitychange/);
});

test("unsupported computer, routine and integration capabilities are explicit and not represented as working features", () => {
  assert.match(inspectorSource, /Computer use/);
  assert.match(inspectorSource, /Routines/);
  assert.match(inspectorSource, /Integrations/);
  assert.match(inspectorSource, /Not implemented/);
  assert.doesNotMatch(inspectorSource, /screen-preview|calendar-grid|RoutineSample/);
});

test("provider credentials and model routes remain runtime-owned and require explicit selection", () => {
  assert.match(providerSettingsSource, /type="password"/);
  assert.match(providerSettingsSource, /runtimeApi\.updateCredential/);
  assert.match(providerSettingsSource, /runtimeApi\.upsertModelConnection/);
  assert.match(providerSettingsSource, /runtimeApi\.saveModelCard/);
  assert.match(providerSettingsSource, /runtimeApi\.saveModelRouting/);
  assert.match(providerSettingsSource, /free_only/);
  assert.match(providerSettingsSource, /No route is activated automatically/);
  assert.match(teammateEditorSource, /runtimeApi\.setTeammateModel/);
  assert.match(teammateEditorSource, /will not fall back to another model/);
  assert.doesNotMatch(providerSettingsSource, /localStorage|console\.(log|debug)/);
});

test("Activity uses persisted objective, run, approval and event records without invented percentages", () => {
  assert.match(activitySource, /runtimeApi\.listObjectives/);
  assert.match(activitySource, /runtimeApi\.getRun/);
  assert.match(activitySource, /runtimeApi\.listEvents/);
  assert.match(activitySource, /runtimeApi\.getRunActivity/);
  assert.match(activitySource, /runtimeApi\.approve/);
  assert.match(activitySource, /runtimeApi\.runCommand/);
  assert.doesNotMatch(activitySource, /percent|completionEstimate|fakeProgress/i);
  assert.match(markerObjectiveSource, /runtimeApi\.createMarkerObjective/);
  assert.match(markerObjectiveSource, /marker-only objective/);
});

test("the Tauri host exposes named runtime operations through the authenticated Rust IPC client", () => {
  assert.match(tauriHostSource, /IpcClient::new\(self\.paths\(\)\?\)/);
  assert.match(tauriHostSource, /RuntimePaths::resolve_with_runtime_dir/);
  assert.match(tauriHostSource, /Command::new\(executable\)/);
  assert.match(tauriHostSource, /Request::Health/);
  assert.match(tauriHostSource, /generate_handler!\[/);
  assert.match(tauriHostSource, /app\.run\(\|app_handle, event\|/);
  assert.match(tauriHostSource, /RunEvent::Exit/);
  assert.match(tauriHostSource, /bridge\.stop_child\(\)/);
  assert.doesNotMatch(tauriHostSource, /fn invoke_runtime_request|std::fs::/);
});

test("the app catches late React errors and renders a safe fallback for a missing mount point", () => {
  assert.match(mainSource, /class AppErrorBoundary/);
  assert.match(mainSource, /createRoot\(rootElement\)\.render/);
  assert.doesNotMatch(mainSource, /invoke\(/);
  assert.doesNotMatch(mainSource, /innerHTML/);
});
