/* tslint:disable */
/* eslint-disable */

export function clear_compare(): void;

export function compare_mode(): number;

export function current_aspect(): number;

export function drag_by(dx: number, dy: number): void;

export function init_viewer(canvas_id: string): Promise<void>;

export function load_bytes(data: Uint8Array | number[], name: string): void;

export function load_rgba(data: Uint8Array | number[], width: number, height: number): void;

export function render_frame(): void;

export function reset_view(): void;

export function resize_viewer(width: number, height: number): void;

export function set_compare_mode(mode: number): void;

export function set_view_mode(mode: number): void;

export function toggle_auto_rotate(): void;

export function upload_compare_rgba(data: Uint8Array | number[], width: number, height: number): void;

export function view_mode(): number;

export function zoom_by_ratio(ratio: number): void;

export function zoom_steps(steps: number): void;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly clear_compare: () => void;
    readonly compare_mode: () => number;
    readonly current_aspect: () => number;
    readonly drag_by: (a: number, b: number) => void;
    readonly init_viewer: (a: number, b: number) => any;
    readonly load_bytes: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly load_rgba: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly render_frame: (a: number) => void;
    readonly reset_view: () => void;
    readonly resize_viewer: (a: number, b: number) => void;
    readonly set_compare_mode: (a: number) => void;
    readonly set_view_mode: (a: number) => void;
    readonly toggle_auto_rotate: () => void;
    readonly upload_compare_rgba: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly view_mode: () => number;
    readonly zoom_by_ratio: (a: number) => void;
    readonly zoom_steps: (a: number) => void;
    readonly __wasm_bindgen_func_elem_2057: (a: number, b: number, c: number, d: any) => void;
    readonly __wasm_bindgen_func_elem_2059: (a: number, b: number, c: any, d: any) => void;
    readonly __wasm_bindgen_func_elem_506: (a: number, b: number, c: any) => void;
    readonly __wasm_bindgen_func_elem_506_20: (a: number, b: number, c: any) => void;
    readonly __wbindgen_export: (a: number, b: number) => number;
    readonly __wbindgen_export2: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_export3: (a: number, b: number, c: number) => void;
    readonly __wbindgen_export4: (a: number) => void;
    readonly __wbindgen_export5: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_export6: (a: number, b: number) => void;
    readonly __wbindgen_add_to_stack_pointer: (a: number) => number;
    readonly __wbindgen_export7: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
