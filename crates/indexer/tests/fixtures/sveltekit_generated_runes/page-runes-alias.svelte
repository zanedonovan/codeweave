<script lang="ts">
import type { PageData as RouteData } from './$types';
let { data }: { data: RouteData } = $props();
</script>
<h1>{data.title}</h1>
