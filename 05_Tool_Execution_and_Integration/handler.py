def call_external_api(tool_name, params):
    return {"executed_tool": tool_name, "params": params}

def execute_tool(plan):
    """
    Input: Tool name and extracted parameters from the orchestration plan.
    Output: ToolResult payload (success data or error status).
    """
    tool_name = plan["tool_name"]
    params = plan["parameters"]
    
    try:
        result = call_external_api(tool_name, params)
        return {"status": "success", "data": result}
    except Exception as e:
        return {"status": "error", "message": str(e)}
