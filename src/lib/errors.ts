import { isApiError } from "../api";

/** A user-safe message for any rejected command. */
export function errorMessage(e: unknown): string {
  return isApiError(e) ? e.message : "Something went wrong. Please try again.";
}

export function errorCode(e: unknown): string | null {
  return isApiError(e) ? e.code : null;
}
