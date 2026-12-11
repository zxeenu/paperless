// Two browsers on a real Reverb server, for tests/live_reverb.rs. Each joins the same presence
// channel as a different member, signed as `POST /broadcasting/auth` would sign it. Prints
// `subscribed` once both are in, then `closed <member>` for each connection Reverb closes, and
// `still-open <member>` for each still connected a second after the first close.
//
// Usage: node reverb_client.mjs <port> <key> <secret> <channel> <member> <other-member>
import { createHmac } from "node:crypto";
import WebSocket from "ws";

const [port, key, secret, channel, ...members] = process.argv.slice(2);
const sockets = new Map();
let subscribed = 0;

setTimeout(() => {
    console.log("timeout");
    process.exit(1);
}, 15_000);

for (const member of members) {
    const socket = new WebSocket(
        `ws://127.0.0.1:${port}/app/${key}?protocol=7&client=js&version=8.4.0`,
    );
    sockets.set(member, socket);

    socket.on("message", (raw) => {
        const message = JSON.parse(raw.toString());
        if (message.event === "pusher:connection_established") {
            const socketId = JSON.parse(message.data).socket_id;
            const channelData = JSON.stringify({ user_id: member, user_info: {} });
            const signature = createHmac("sha256", secret)
                .update(`${socketId}:${channel}:${channelData}`)
                .digest("hex");
            socket.send(
                JSON.stringify({
                    event: "pusher:subscribe",
                    data: { channel, auth: `${key}:${signature}`, channel_data: channelData },
                }),
            );
        } else if (message.event === "pusher_internal:subscription_succeeded") {
            subscribed += 1;
            if (subscribed === members.length) console.log("subscribed");
        } else if (
            message.event === "pusher:error" ||
            message.event === "pusher:subscription_error"
        ) {
            console.log(`error ${member} ${JSON.stringify(message.data)}`);
            process.exit(1);
        }
    });

    socket.on("close", () => {
        console.log(`closed ${member}`);
        setTimeout(() => {
            for (const [other, otherSocket] of sockets) {
                if (otherSocket.readyState === WebSocket.OPEN) console.log(`still-open ${other}`);
            }
            process.exit(0);
        }, 1_000);
    });
}
