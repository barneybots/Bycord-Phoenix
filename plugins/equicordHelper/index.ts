import { addMessageAccessory, removeMessageAccessory } from "@api/MessageAccessories";
import { updateMessage } from "@api/MessageUpdater";
import { isPluginEnabled, isPluginRequired, pluginRequiresRestart, plugins } from "@api/PluginManager";
import { RestAPI } from "@api/RestAPI";
import { Settings } from "@api/Settings";
import { ChannelStore, GuildStore, UserStore } from "@api/Stores";
import { Devs, EquicordDevs } from "@utils/constants";
import { openInviteModal } from "@utils/discord";
import { confirmAction, openModal } from "@utils/modal";
import { relaunch, showToast } from "@utils/native";
import definePlugin from "@utils/types";

const GUILD_ID = "1173279886065029291";
const SUPPORT_CHANNEL_ID = "1297590739911573585";
const EQUIBOT_USER_ID = "1243063117852835941";
const HELPER_ROLE_ID = "1509542478905213088";
const VC_SUPPORT_CHANNEL_ID = "1026515880080842772";
const COMMUNITY_INVITE = "eqp";

let clicked = false;

function extractPluginLinks(msg: Record<string, any>): { name: string; url: string; description?: string; }[] {
    const found: { name: string; url: string; description?: string; }[] = [];
    const seen = new Set<string>();

    const pushUrl = (rawUrl: unknown, description?: string) => {
        if (typeof rawUrl !== "string") return;
        if (!rawUrl.startsWith("https://equicord.org/plugins/") && !rawUrl.startsWith("https://vencord.dev/plugins/")) return;
        const parsed = URL.parse(rawUrl);
        const pluginName = parsed?.pathname.split("/")[2];
        if (!pluginName) return;
        const key = pluginName.toLowerCase();
        if (seen.has(key)) return;
        seen.add(key);
        found.push({ name: pluginName, url: rawUrl, description });
    };

    if (msg.author?.id !== EQUIBOT_USER_ID && Array.isArray(msg.embeds)) {
        for (const embed of msg.embeds) {
            pushUrl(embed?.url, typeof embed?.description === "string" ? embed.description : undefined);
        }
    }

    const firstComponents = Array.isArray(msg.components?.[0]?.components) ? msg.components[0].components : [];
    if (msg.author?.id === EQUIBOT_USER_ID && firstComponents.length >= 4) {
        const description = typeof firstComponents[1]?.content === "string" ? firstComponents[1].content : undefined;
        const nested = firstComponents.find((c: any) => Array.isArray(c?.components))?.components?.[0];
        pushUrl(nested?.url, description);
    }

    return found;
}

definePlugin({
    name: "EquicordHelper",
    description: "Used to provide support and fix discord caused crashes.",
    tags: ["Utility"],
    authors: [Devs.thororen, Devs.nyx, EquicordDevs.Naibuu],
    required: true,

    start() {
        addMessageAccessory("EquicordHelper", ({ message: msg }) => {
            const guildId = msg.guild_id || ChannelStore.getChannel(msg.channel_id)?.guild_id;
            const authorId = msg.author?.id;
            if (guildId !== GUILD_ID || !authorId) return null;
            const isBot = authorId === EQUIBOT_USER_ID;
            const contentLower = typeof msg.content === "string" ? msg.content.toLowerCase() : "";
            const startsWithEnable = contentLower.startsWith("enable");
            const startsWithDisable = contentLower.startsWith("disable");
            if (!isBot) {
                if (!startsWithEnable && !startsWithDisable && !msg.embeds?.length) return null;
                const roles = msg.member?.roles ?? GuildStore.getGuild(guildId)?.members?.find(
                    (member: { user?: { id: string; }; user_id?: string; }) => (member.user?.id ?? member.user_id) === authorId
                )?.roles;
                if (!Array.isArray(roles) || !roles.includes(HELPER_ROLE_ID)) return null;
            }

            const nodes: Equicord.UiNode[] = [];

            if (!isBot && (startsWithEnable || startsWithDisable)) {
                const backtickWords = (contentLower.match(/`\w+`/g) ?? []).map((w: string) => w.slice(1, -1));
                const matchedName = Object.keys(plugins)
                    .filter(name => backtickWords.includes(name.toLowerCase()))
                    .sort((a, b) => b.length - a.length)[0];
                if (matchedName && !plugins[matchedName].required && !matchedName.endsWith("API")) {
                    const isEnabled = isPluginEnabled(matchedName);
                    const actionable = (startsWithDisable && isEnabled) || (startsWithEnable && !isEnabled);
                    nodes.push({
                        type: "button",
                        id: "vc-plugin-toggle",
                        label: actionable
                            ? `${isEnabled ? "Disable" : "Enable"} ${matchedName}`
                            : `${matchedName} is already ${isEnabled ? "enabled" : "disabled"}`,
                        variant: !actionable ? "secondary" : (isEnabled ? "danger" : "positive"),
                        size: "small",
                        disabled: !actionable,
                        action: `toggle:${matchedName}`,
                    });
                }
            }

            for (const link of extractPluginLinks(msg)) {
                const name = Object.keys(plugins).find(p => p.toLowerCase() === link.name.toLowerCase());
                const required = !!name && isPluginRequired(name);
                const unavailable = "This plugin is unavailable in this build of Bycord.";
                nodes.push({
                    type: "card",
                    children: [{
                        type: "row",
                        align: "center",
                        children: [
                            name
                                ? { type: "button", id: `settings-${name}`, label: "", icon: "icons/Settings.svg", tooltip: "Settings", action: `settings:${name}` }
                                : { type: "icon", icon: "icons/Warning.svg", tooltip: unavailable },
                            ...(required ? [{ type: "icon" as const, icon: "icons/Lock.svg", tooltip: "Bycord requires this plugin." }] : []),
                            {
                                type: "switch",
                                id: `card-${link.name}`,
                                label: name ?? link.name,
                                description: name ? plugins[name].description : link.description || unavailable,
                                value: !!name && isPluginEnabled(name),
                                disabled: !name || required,
                                action: name ? `card:${name}` : "",
                            },
                        ],
                    }],
                });
            }

            return nodes.length ? nodes : null;
        }, undefined, event => {
            const [kind, name] = (event.action ?? "").split(":");
            if (!plugins[name]) return;
            if (kind === "settings") {
                openModal({ title: name, size: "lg", body: { type: "plugin_settings", name } });
                return;
            }
            if ((kind !== "toggle" && kind !== "card") || isPluginRequired(name)) return;
            const wasEnabled = isPluginEnabled(name);
            if (kind === "toggle" && pluginRequiresRestart(plugins[name])) {
                confirmAction({
                    title: "Restart Required",
                    body: "Some plugins require a restart to fully disable.\n\nWould you like to restart now?",
                    confirmText: "Restart Now",
                    onConfirm() {
                        Settings.plugins[name].enabled = !wasEnabled;
                        relaunch?.();
                    },
                });
                return;
            }
            Settings.plugins[name].enabled = !wasEnabled;
            if (kind === "toggle") showToast?.(`${wasEnabled ? "Disable" : "Enable"} ${name}`, "success");
            else if (pluginRequiresRestart(plugins[name])) showToast?.("A restart is required for the change to take effect!");
            if (event.channelId && event.messageId) updateMessage(event.channelId, event.messageId);
        });
    },

    stop() {
        clicked = false;
        removeMessageAccessory("EquicordHelper");
    },

    gateway: {
        "equicord:channel-select"({ channelId }: { channelId: string; }) {
            if (channelId !== VC_SUPPORT_CHANNEL_ID && channelId !== SUPPORT_CHANNEL_ID || clicked) return;
            const selfId = UserStore.getCurrentUser()?.id;
            if (!selfId || [...Object.values(Devs), ...Object.values(EquicordDevs)].some(dev => dev.id === selfId)) return;
            const modal = openModal({
                title: "Bycord is not supported here",
                size: "sm",
                body: { type: "text", text: "You are using Bycord, and the Vencord and Equicord teams do not answer for it. Please ask in the Bycord community first." },
                footer: [
                    { label: "Continue", variant: "secondary", action: "cancel" },
                    { label: "Bycord Community", variant: "primary", action: "confirm" },
                ],
                onAction(action) {
                    if (action === "cancel") clicked = true;
                    else void openInviteModal(COMMUNITY_INVITE).catch(() => showToast?.("Could not open the invite.", "danger"));
                    modal.close();
                },
            });
        },
    },
});
