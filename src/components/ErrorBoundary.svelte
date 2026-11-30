<script lang="ts">
  import { humanizeError, errorMessage } from '../lib/errors';

  interface Props {
    /** Label untuk diagnostik, mis. "Home". */
    name?: string;
    children?: import('svelte').Snippet;
  }

  let { name = 'View', children }: Props = $props();

  let error = $state<unknown>(null);

  function handleError(err: unknown) {
    console.error(`[ErrorBoundary:${name}]`, err);
    error = err;
  }

  function reset() {
    error = null;
  }
</script>

<svelte:boundary onerror={handleError}>
  {@render children?.()}

  {#snippet failed(e)}
    <div class="eb" role="alert" aria-live="assertive">
      <div class="eb-card">
        <div class="eb-title">Failed to load {name}</div>
        <p class="eb-msg">{errorMessage(e, `loading ${name}`)}</p>
        <details class="eb-detail">
          <summary>Technical details</summary>
          <pre>{humanizeError(e).detail}</pre>
        </details>
        <div class="eb-actions">
          <button type="button" class="eb-btn eb-btn-primary" onclick={reset}>Try again</button>
        </div>
      </div>
    </div>
  {/snippet}
</svelte:boundary>

<style>
  .eb {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 200px;
    padding: 24px;
  }
  .eb-card {
    max-width: 420px;
    width: 100%;
    background: #1a1a22;
    border: 1px solid rgba(244, 63, 94, 0.35);
    border-radius: 14px;
    padding: 20px 22px;
    color: #f4f4f6;
  }
  .eb-title {
    font-weight: 700;
    font-size: 15px;
    margin-bottom: 6px;
  }
  .eb-msg {
    font-size: 13px;
    color: rgba(244, 244, 246, 0.75);
    line-height: 1.5;
    margin: 0 0 12px;
  }
  .eb-detail {
    font-size: 11px;
    color: rgba(244, 244, 246, 0.55);
    margin-bottom: 14px;
  }
  .eb-detail summary {
    cursor: pointer;
    user-select: none;
  }
  .eb-detail pre {
    white-space: pre-wrap;
    word-break: break-word;
    background: #0e0e14;
    border-radius: 8px;
    padding: 10px;
    max-height: 120px;
    overflow: auto;
    margin-top: 8px;
  }
  .eb-actions {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
  }
  .eb-btn {
    font-size: 12px;
    font-weight: 600;
    padding: 8px 16px;
    border-radius: 8px;
    border: none;
    cursor: pointer;
  }
  .eb-btn-primary {
    background: #f43f5e;
    color: #fff;
  }
  .eb-btn-primary:hover {
    background: #e11d48;
  }
</style>
