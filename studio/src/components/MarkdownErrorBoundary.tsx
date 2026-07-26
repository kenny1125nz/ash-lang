import { Component, ErrorInfo, ReactNode } from "react";

interface MarkdownErrorBoundaryProps {
  children: ReactNode;
  rawContent: string;
}

interface MarkdownErrorBoundaryState {
  hasError: boolean;
}

export class MarkdownErrorBoundary extends Component<
  MarkdownErrorBoundaryProps,
  MarkdownErrorBoundaryState
> {
  constructor(props: MarkdownErrorBoundaryProps) {
    super(props);
    this.state = { hasError: false };
  }

  static getDerivedStateFromError(): MarkdownErrorBoundaryState {
    return { hasError: true };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.warn("Markdown render error:", error.message, info);
  }

  componentDidUpdate(prevProps: MarkdownErrorBoundaryProps) {
    if (prevProps.rawContent !== this.props.rawContent) {
      this.setState({ hasError: false });
    }
  }

  render() {
    if (this.state.hasError) {
      return (
        <div className="render-error-fallback">
          <p className="render-error-warning">Render error — showing raw text</p>
          <pre className="render-error-raw">{this.props.rawContent}</pre>
        </div>
      );
    }
    return this.props.children;
  }
}
