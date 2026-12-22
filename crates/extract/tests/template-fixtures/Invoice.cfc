<cfcomponent extends="BaseInvoice" implements="Payable,Refundable">
  <cffunction name="total" access="public">
    <cfargument name="id" type="numeric">
    <cfset amount = loadInvoice(id)>
    <cfquery name="rows">SELECT * FROM invoice WHERE id = #getId()#</cfquery>
    <cfscript>audit(id);</cfscript>
  </cffunction>
</cfcomponent>
