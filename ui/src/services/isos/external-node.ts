import type { ExternalNodeRequest, ExternalNodeReply } from '../../../../contract/client/isos.v0.1.1';
export type { ExternalNodeRequest, ExternalNodeReply } from '../../../../contract/client/isos.v0.1.1';
import { request } from './api-client';

export function callExternalNode(input: ExternalNodeRequest): Promise<ExternalNodeReply> {
  return request('/nodes/external', 'POST', input);
}
