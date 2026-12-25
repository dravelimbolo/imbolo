import { client } from "./generated/client.gen";
import { t } from "./language";

/** Adresse de l'API. L'application sert le client et l'API : la même origine suffit. */
export const API = `${window.location.origin}/api/v1`;

client.setConfig({ baseUrl: API });

/** Refus ou panne, avec le message à montrer. */
export class ApiError extends Error {
  /** Code HTTP, ou 0 si l'application est injoignable. */
  readonly status: number;
  /** Message de chaque champ incorrect. */
  readonly fields: Record<string, string>;

  constructor(
    status: number,
    message: string,
    fields: Record<string, string> = {},
  ) {
    super(message);
    this.status = status;
    this.fields = fields;
  }
}

interface Answer<T> {
  data?: T;
  error?: unknown;
  response?: Response;
}

/** Rend le contenu d'une réponse, ou lève une ApiError. */
export async function call<T>(request: Promise<Answer<T>>): Promise<T> {
  const answer = await send(request);
  return answer.data as T;
}

/** Rend une page de liste et le nombre total d'éléments. */
export async function callList<T>(
  request: Promise<Answer<T[]>>,
): Promise<{ items: T[]; total: number }> {
  const { data = [], response } = await send(request);
  const total = Number(response?.headers.get("x-total-count") ?? data.length);
  return { items: data, total };
}

async function send<T>(request: Promise<Answer<T>>): Promise<Answer<T>> {
  const answer = await request.catch((): Answer<T> => ({}));
  if (answer.response?.ok) return answer;
  throw describe(answer);
}

function describe({ error, response }: Answer<unknown>): ApiError {
  if (!response)
    return new ApiError(0, t("connexion impossible, réessayer plus tard"));
  const body = (typeof error === "object" ? error : null) as {
    message?: string;
    fields?: Record<string, string>;
  } | null;
  const message = body?.message ?? t("une erreur est survenue");
  return new ApiError(response.status, message, body?.fields);
}

/** Vrai pour un refus de l'API, qui ne change pas en recommençant. */
export function isRefusal(error: Error): boolean {
  return error instanceof ApiError && error.status >= 400 && error.status < 500;
}

/** Messages des champs incorrects d'une erreur. */
export function fieldsOf(error: Error | null): Record<string, string> {
  return error instanceof ApiError ? error.fields : {};
}
