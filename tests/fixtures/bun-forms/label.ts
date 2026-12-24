import { rate } from "./rate";

export const atLoad = rate();
export const atCall = (): string => rate();
