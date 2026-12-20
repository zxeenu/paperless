/**
 * What a file's own seal says, when Paperless has no record of the file: `changed` since it was
 * sealed, or `intact`, so sealed in Paperless's name but not a copy it knows of.
 */
export type FileSeal = "changed" | "intact";

/** How `src/seal/slot.rs` names the seal's field. */
const FIELD = /\(PaperlessSeal[0-9A-F]{8}\)/;
const BYTE_RANGE = /\/ByteRange\s*\[\s*0\s+(\d+)\s+(\d+)\s+(\d+)\s*\]/g;

/** A SHA-256 as the signature holds it: an OCTET STRING of 32 bytes. */
const DIGEST_PREFIX = "0420";

/**
 * Reads a Paperless seal in `bytes`, here in the browser, or `null` when there's none. It compares
 * the file with the hash that was sealed, and doesn't check who sealed it: a file is only
 * confirmed by Paperless's record of it.
 */
export async function readSeal(bytes: ArrayBuffer): Promise<FileSeal | null> {
    // One character per byte, so positions in the text are positions in the file.
    const text = new TextDecoder("latin1").decode(bytes);
    if (!FIELD.test(text)) return null;

    for (const [, start, end, length] of text.matchAll(BYTE_RANGE)) {
        const [before, after, rest] = [Number(start), Number(end), Number(length)];
        if (before >= after || after + rest !== bytes.byteLength) continue;

        const covered = new Uint8Array(before + rest);
        covered.set(new Uint8Array(bytes, 0, before));
        covered.set(new Uint8Array(bytes, after, rest), before);
        const signature = text.slice(before + 1, after - 1).toLowerCase();
        if (signature.includes(DIGEST_PREFIX + (await sha256Hex(covered)))) return "intact";
    }

    return "changed";
}

/** The SHA-256 of `bytes` in lowercase hex. */
export async function sha256Hex(bytes: BufferSource): Promise<string> {
    const digest = await crypto.subtle.digest("SHA-256", bytes);
    return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join(
        "",
    );
}
