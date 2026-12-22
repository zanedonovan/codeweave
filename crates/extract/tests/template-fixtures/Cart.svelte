<script lang="ts">
export function checkout(n: number) { return pay(n) }
</script>
<Panel>{formatMoney(total)}</Panel>
<style>.panel { color: red }</style>
