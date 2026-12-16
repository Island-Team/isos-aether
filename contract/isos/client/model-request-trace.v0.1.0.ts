/** Bounded, text-only preview of a single submitted model request. */
export interface ModelRequestTrace {
  request_id: string
  truncated: boolean
  messages: {
    role: string
    parts: ({ type: 'text'; text: string } | { type: 'image' })[]
  }[]
}
