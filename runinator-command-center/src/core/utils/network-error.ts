import { errorMessage } from "./format";

export function isNetworkError(error: unknown): boolean {
  if (error instanceof Error && error.name === "NetworkError") {
    return true;
  }

  const message = errorMessage(error).toLowerCase();
  return (
    message === "no service discovered" ||
    message.startsWith("error sending request for url") ||
    message.startsWith("tcp connect error:") ||
    message.includes("failed to fetch") ||
    message.includes("fetch failed") ||
    message.includes("load failed") ||
    message.includes("networkerror") ||
    message.includes("network request failed")
  );
}

export function normalizeNetworkError(error: unknown): unknown {
  if (!isNetworkError(error) || (error instanceof Error && error.name === "NetworkError")) {
    return error;
  }

  const normalized = new Error("Cannot reach Runinator. Check the service connection.", {
    cause: error,
  });
  normalized.name = "NetworkError";
  return normalized;
}
