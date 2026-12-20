declare module "plotly.js-dist-min" {
  namespace Plotly {
    type Data = Record<string, any>;
    type Layout = Record<string, any>;
    type Config = Record<string, any>;
  }
  const Plotly: {
    react(
      root: HTMLElement,
      data: Plotly.Data[],
      layout?: Partial<Plotly.Layout>,
      config?: Partial<Plotly.Config>
    ): Promise<void>;
    downloadImage(
      root: HTMLElement,
      opts: { format: string; width?: number; height?: number; filename?: string }
    ): Promise<string>;
    purge(root: HTMLElement): void;
  };
  export default Plotly;
}
