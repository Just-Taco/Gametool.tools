<script lang="ts">
  type Props = {
    checked: boolean;
    label?: string;
    hint?: string;
    onchange?: (value: boolean) => void;
  };

  let { checked = $bindable(), label, hint, onchange }: Props = $props();

  function toggle() {
    checked = !checked;
    onchange?.(checked);
  }
</script>

{#if label}
  <div class="spread">
    <div>
      <div style="font-size:12.5px;font-weight:550">{label}</div>
      {#if hint}<div class="muted tiny">{hint}</div>{/if}
    </div>
    <button
      class="switch"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onclick={toggle}
    ></button>
  </div>
{:else}
  <button
    class="switch"
    role="switch"
    aria-checked={checked}
    aria-label={hint ?? "Toggle"}
    onclick={toggle}
  ></button>
{/if}
