import { StructuredText } from '@/components/ui/StructuredValue';
import React from 'react';
import { browserLog } from '@/services/isos/browser-logs';
import type { Language } from '@/types';

export class GraphErrorBoundary extends React.Component<
  { children: React.ReactNode; lang: Language; onOpenLogs: () => void },
  { error: Error | null }
> {
  state = { error: null as Error | null };

  static getDerivedStateFromError(error: Error): { error: Error } {
    return { error };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo): void {
    browserLog(
      'error',
      `Graph editor render failed: ${error.stack || error.message}\n${info.componentStack}`,
    );
  }

  render(): React.ReactNode {
    if (!this.state.error) return this.props.children;
    return (
      <div role="alert" className="isos-workbench__graph-error">
        <h2>{this.props.lang === 'cn' ? '节点图显示失败' : 'Node graph display failed'}</h2>
        <p>
          {this.props.lang === 'cn'
            ? '查看错误并重试；若再次失败，请打开浏览器日志。'
            : 'Review the error and retry. If it fails again, open browser logs.'}
        </p>
        <div className="isos-workbench__graph-error-detail">
          <StructuredText text={this.state.error.message} />
        </div>
        <button type="button" onClick={this.props.onOpenLogs}>
          {this.props.lang === 'cn' ? '打开日志' : 'Open logs'}
        </button>
        <button type="button" onClick={() => this.setState({ error: null })}>
          {this.props.lang === 'cn' ? '重试显示' : 'Retry display'}
        </button>
      </div>
    );
  }
}
