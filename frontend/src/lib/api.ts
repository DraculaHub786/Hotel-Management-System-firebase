let csrfToken = '';

export function setCsrfToken(token: string) {
  if (token) csrfToken = token;
}

export function getCsrfToken(): string {
  return csrfToken;
}

export class ApiError extends Error {
  status: number;
  errors: Record<string, string>;

  constructor(message: string, status = 400, errors: Record<string, string> = {}) {
    super(message);
    this.status = status;
    this.errors = errors;
  }
}

export async function apiRequest<T = any>(
  url: string,
  options: {
    method?: string;
    body?: any;
    headers?: Record<string, string>;
  } = {},
): Promise<T> {
  const method = (options.method ?? 'GET').toUpperCase();
  const headers: Record<string, string> = {
    ...(options.headers ?? {}),
  };

  let bodyStr: string | undefined;
  if (options.body !== undefined) {
    headers['Content-Type'] = 'application/json';
    bodyStr = typeof options.body === 'string' ? options.body : JSON.stringify(options.body);
  }

  if (!['GET', 'HEAD', 'OPTIONS'].includes(method) && csrfToken) {
    headers['X-CSRF-Token'] = csrfToken;
  }

  const res = await fetch(url, {
    method,
    headers,
    body: bodyStr,
    credentials: 'include',
  });

  const respCsrf = res.headers.get('X-CSRF-Token');
  if (respCsrf) csrfToken = respCsrf;

  const text = await res.text();
  let parsed: any = null;
  try {
    parsed = text ? JSON.parse(text) : {};
  } catch {
    parsed = { message: text };
  }

  if (!res.ok || parsed?.ok === false) {
    throw new ApiError(
      parsed?.message || `Request failed (${res.status})`,
      res.status,
      parsed?.errors ?? {},
    );
  }

  if (parsed && 'data' in parsed) {
    if (parsed.data?.csrf_token) csrfToken = parsed.data.csrf_token;
    return parsed.data as T;
  }

  return parsed as T;
}
