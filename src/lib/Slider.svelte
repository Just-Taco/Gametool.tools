<script lang="ts">
  type Props = {
    label: string;
    value: number;
    min: number;
    max: number;
    step?: number;
    unit?: string;
    digits?: number;
    /** double-click the label to jump back to this */
    reset?: number;
    onchange?: () => void;
  };

  let {
    label,
    value = $bindable(),
    min,
    max,
    step = 1,
    unit = "",
    digits = 0,
    reset,
    onchange,
  }: Props = $props();

  let fill = $derived(((value - min) / (max - min)) * 100);

  function restore() {
    if (reset === undefined) return;
    value = reset;
    onchange?.();
  }
</script>

<div class="field">
  <div class="field-head">
    <span
      class="field-label"
      ondblclick={restore}
      title={reset !== undefined ? "Double-click to reset" : undefined}
      role="presentation">{label}</span
    >
    <span class="field-value">{value.toFixed(digits)}{unit}</span>
  </div>
  <input
    type="range"
    {min}
    {max}
    {step}
    bind:value
    oninput={onchange}
    style="--fill:{fill}%"
    aria-label={label}
  />
</div>
