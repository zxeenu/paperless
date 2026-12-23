import { act } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vite-plus/test";

const api = vi.hoisted(() => ({ POST: vi.fn() }));
vi.mock("@/lib/api", async (original) => ({
    ...(await original<typeof import("@/lib/api")>()),
    api,
}));

/** Storage's side of an upload: each request waits until the test answers it. */
class FakeRequest {
    static sent: FakeRequest[] = [];
    upload: { onprogress?: (event: Partial<ProgressEvent>) => void } = {};
    onload?: () => void;
    onerror?: () => void;
    onabort?: () => void;
    status = 0;
    url = "";
    body?: File;
    open(_method: string, url: string) {
        this.url = url;
    }
    setRequestHeader() {}
    send(body: File) {
        this.body = body;
        FakeRequest.sent.push(this);
    }
    progress(percent: number) {
        this.upload.onprogress?.({ lengthComputable: true, loaded: percent, total: 100 });
    }
    finished = false;
    finish(status = 200) {
        this.finished = true;
        this.status = status;
        this.onload?.();
    }
}

const pdf = (name: string) => new File(["%PDF-1.7"], name, { type: "application/pdf" });
/** Lets the queue move on and React show it. */
const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

/** The queue, fresh for each test: it's kept in the module, outside React. */
async function freshQueue() {
    vi.resetModules();
    return import("./uploads");
}

/** What the tray would show, as `useUploads` reads it. */
async function trayOf(uploads: Awaited<ReturnType<typeof freshQueue>>) {
    const { renderHook } = await import("@testing-library/react");
    return renderHook(() => uploads.useUploads());
}

describe("uploads", () => {
    beforeEach(() => {
        FakeRequest.sent = [];
        vi.stubGlobal("XMLHttpRequest", FakeRequest);
        api.POST.mockImplementation(async (_path, { body }) => ({
            data: {
                url: `https://s3.example/${body.original_filename}`,
                method: "PUT",
                headers: {},
                key: body.original_filename,
            },
        }));
    });

    // Each test loads the queue afresh, but the copies before it still listen for the tab
    // closing; their uploads are finished so they don't answer for this one.
    afterEach(async () => {
        for (let request = FakeRequest.sent.find((r) => !r.finished); request; ) {
            request.finish();
            await settle();
            request = FakeRequest.sent.find((r) => !r.finished);
        }
    });

    it("sends files one at a time, in the order they were queued", async () => {
        const uploads = await freshQueue();
        const tray = await trayOf(uploads);

        uploads.queueUploads([pdf("a.pdf"), pdf("b.pdf")], ["folder-1"]);
        await settle();

        expect(FakeRequest.sent.map((request) => request.url)).toEqual([
            "https://s3.example/a.pdf",
        ]);
        expect(api.POST).toHaveBeenCalledWith(
            "/documents/upload/start",
            expect.objectContaining({
                body: expect.objectContaining({
                    original_filename: "a.pdf",
                    folder_ids: ["folder-1"],
                }),
            }),
        );
        expect(tray.result.current.map(({ status }) => status)).toEqual(["uploading", "pending"]);

        act(() => FakeRequest.sent[0].progress(40));
        expect(tray.result.current[0].progress).toBe(40);

        FakeRequest.sent[0].finish();
        await settle();
        expect(FakeRequest.sent.map((request) => request.url)).toEqual([
            "https://s3.example/a.pdf",
            "https://s3.example/b.pdf",
        ]);

        FakeRequest.sent[1].finish();
        await settle();
        expect(tray.result.current.map(({ status }) => status)).toEqual(["uploaded", "uploaded"]);
    });

    it("tells listeners as each file arrives, until they stop listening", async () => {
        const uploads = await freshQueue();
        const arrived = vi.fn();
        const stop = uploads.onUploaded(arrived);

        uploads.queueUploads([pdf("a.pdf"), pdf("b.pdf")], []);
        await settle();
        FakeRequest.sent[0].finish();
        await settle();
        expect(arrived).toHaveBeenCalledTimes(1);

        stop();
        FakeRequest.sent[1].finish();
        await settle();
        expect(arrived).toHaveBeenCalledTimes(1);
    });

    it("keeps a failed file with its reason, carries on, and sends it again on retry", async () => {
        const uploads = await freshQueue();
        const tray = await trayOf(uploads);

        uploads.queueUploads([pdf("a.pdf"), pdf("b.pdf")], []);
        await settle();
        FakeRequest.sent[0].finish(500);
        await settle();

        const [failed, next] = tray.result.current;
        expect(failed.status).toBe("failed");
        expect(failed.error).toMatch(/500/);
        expect(next.status).toBe("uploading");

        FakeRequest.sent[1].finish();
        await settle();
        act(() => uploads.retryUpload(failed.id));
        await settle();
        expect(FakeRequest.sent).toHaveLength(3);
        FakeRequest.sent[2].finish();
        await settle();
        expect(tray.result.current.map(({ status }) => status)).toEqual(["uploaded", "uploaded"]);
    });

    it("shows the server's reason when it refuses to start an upload", async () => {
        const uploads = await freshQueue();
        const tray = await trayOf(uploads);
        api.POST.mockResolvedValueOnce({ error: { message: "That file is too big." } });

        uploads.queueUploads([pdf("big.pdf")], []);
        await settle();

        expect(FakeRequest.sent).toHaveLength(0);
        expect(tray.result.current[0]).toMatchObject({
            status: "failed",
            error: "That file is too big.",
        });
    });

    it("clears what's finished and keeps what's still going", async () => {
        const uploads = await freshQueue();
        const tray = await trayOf(uploads);

        uploads.queueUploads([pdf("a.pdf"), pdf("b.pdf")], []);
        await settle();
        FakeRequest.sent[0].finish();
        await settle();
        act(() => uploads.clearFinishedUploads());

        expect(tray.result.current.map(({ file }) => file.name)).toEqual(["b.pdf"]);
    });

    it("asks before the tab closes only while something is still uploading", async () => {
        const uploads = await freshQueue();
        const leaving = () => {
            const event = new Event("beforeunload", { cancelable: true });
            window.dispatchEvent(event);
            return event.defaultPrevented;
        };

        uploads.queueUploads([pdf("a.pdf")], []);
        await settle();
        expect(leaving()).toBe(true);

        FakeRequest.sent[0].finish();
        await settle();
        expect(leaving()).toBe(false);
    });
});
